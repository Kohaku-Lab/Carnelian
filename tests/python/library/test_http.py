"""Exercise the standard HTTP client against a loopback server."""

import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Event, Thread

import pytest
from programs import lines

SIZE = 10 * 1024 * 1024 + 1


class Shop(BaseHTTPRequestHandler):
    """A store with redirects, typed responses and interrupted downloads."""

    protocol_version = "HTTP/1.1"

    def reply(self, status: int, body: bytes = b"", location: str = ""):
        """Send one status and body, optionally with a redirect target."""
        self.send_response(status)
        if location:
            self.send_header("Location", location)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("X-Store", "tea")
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        """Record the received JSON and return a receipt or a redirect."""
        data = self.rfile.read(int(self.headers["Content-Length"]))
        self.server.orders.append((self.headers.get_all("Content-Type"), json.loads(data)))
        if self.path == "/redirect":
            self.reply(307, location="/order")
        else:
            self.reply(201, b'{"receipt":7,"price":12.500}')

    def do_GET(self):
        """Serve each fixture with its own response status and body."""
        path = self.path.split("?")[0]
        if path == "/stock":
            self.reply(200, b'[{"count":4,"extra":true}]')
        elif path == "/bad":
            self.reply(200, b'[{"count":"none"}]')
        elif path == "/status":
            self.reply(503, b"unavailable")
        elif path.startswith("/hop/"):
            n = int(path.split("/")[-1])
            target = f"/hop/{n - 1}" if n > 1 else "/auth"
            self.reply(302, location=target)
        elif path == "/other":
            self.reply(301, location=f"http://localhost:{self.server.server_port}/auth")
        elif path == "/auth":
            self.reply(200, self.headers.get("Authorization", "absent").encode())
        elif path == "/large":
            self.reply(200, b"x" * SIZE)
        elif path == "/file":
            self.reply(302, location="/large")
        elif path == "/steady":
            self.send_response(200)
            self.send_header("Content-Length", "8")
            self.end_headers()
            for _ in range(8):
                self.server.finish.wait(0.1)
                self.wfile.write(b"x")
        elif path in ("/slow", "/short"):
            self.send_response(200)
            self.send_header("Content-Length", "7")
            self.end_headers()
            self.wfile.write(b"short")
            if path == "/slow":
                self.server.finish.wait(5)
            self.close_connection = True
        else:
            self.reply(404)


@pytest.fixture
def shop(monkeypatch):
    """Keep all traffic on loopback, regardless of proxy environment variables."""
    for name in ("NO_PROXY", "no_proxy"):
        monkeypatch.setenv(name, "127.0.0.1,localhost")
    with ThreadingHTTPServer(("127.0.0.1", 0), Shop) as server:
        server.orders = []
        server.finish = Event()
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}", server
        finally:
            server.finish.set()
            server.shutdown()
            thread.join()


def test_typed_requests(folder: Path, shop):
    """JSON uses public fields for both module functions and Response.json."""
    url, server = shop
    (folder / "model.crn").write_text(
        """from std.decimal import Decimal

class Stock:
    count: int

class Order:
    item: str
    _secret: int = 3

class Receipt:
    receipt: int
    price: Decimal
""",
        encoding="utf-8",
    )
    program = """
from std.http import get_json, post_json, HttpError
from std.json import JsonError
from .model import Stock, Order, Receipt


def main():
    rows = get_json[list[Stock]](BASE + "/stock") or stop
    print(rows[0].count)
    reply = post_json(BASE + "/order", Order("茶")) or stop
    receipt = reply.json[Receipt]() or stop
    print(reply.status, receipt.receipt, receipt.price)
    print(reply.header("x-STORE"), reply.header("missing"))
    try:
        get_json[list[Stock]](BASE + "/bad?token=private")
    except JsonError as error:
        print(error)
    except HttpError:
        assert False
    try:
        post_json(BASE + "/redirect", Order("milk"), headers={"content-type": "application/json"})
    except HttpError as error:
        print(error.status)
"""
    assert lines(folder, program, base=url) == [
        "4",
        "201 7 12.500",
        "tea None",
        f'{url}/bad: line 1, column 11: [0].count: expected int, got "none"',
        "307",
    ]
    assert server.orders == [
        (["application/json"], {"item": "茶"}),
        (["application/json"], {"item": "milk"}),
    ]


def test_redirects_and_failures(folder: Path, shop):
    """GET follows ten redirects, drops cross-host credentials and checks status first."""
    url, _ = shop
    program = """
from std.http import get, get_json, HttpError
from std.json import JsonError


def main():
    for path in ["/hop/10", "/other"]:
        reply = get(BASE + path, headers={"Authorization": "test"}) or stop
        print(reply.text() or stop)
    raw = get(BASE + "/status", check=False) or stop
    print(raw.status, raw.text() or stop)
    try:
        get_json[int](BASE + "/status?key=secret")
    except JsonError:
        assert False
    except HttpError as error:
        print(error)
    try:
        get(BASE + "/hop/11")
    except HttpError as error:
        print(error.status)
    try:
        get(BASE + "/slow", timeout=0.5)
    except HttpError as error:
        print(error.timed_out)
    try:
        get("bad")
    except HttpError as error:
        print(error.status)
"""
    assert lines(folder, program, base=url) == [
        "test",
        "absent",
        "503 unavailable",
        f"{url}/status: HTTP 503 Service Unavailable",
        "302",
        "True",
        "None",
    ]


def test_download(folder: Path, shop):
    """Interrupted downloads preserve existing files; large responses have no 10 MiB limit."""
    url, _ = shop
    target = folder / "archive.bin"
    target.write_bytes(b"old")
    mode = target.stat().st_mode
    program = """
from std.http import get, download, HttpError


def main():
    for path in ["/status", "/short", "/slow"]:
        try:
            download(BASE + path, TARGET, timeout=0.5)
        except HttpError as error:
            print(error.status, error.timed_out, read_bytes(TARGET) or stop)
        except IoError:
            assert False
    download(BASE + "/steady", TARGET, timeout=0.5) or stop
    print(read_bytes(TARGET) or stop)
    data = get(BASE + "/large") or stop
    print(len(data.body))
    download(BASE + "/file", TARGET) or stop
"""
    assert lines(folder, program, base=url, target=str(target)) == [
        "503 False b'old'",
        "200 False b'old'",
        "200 True b'old'",
        "b'xxxxxxxx'",
        str(SIZE),
    ]
    assert target.read_bytes() == b"x" * SIZE
    assert target.stat().st_mode == mode
    assert {p.name for p in folder.iterdir()} == {target.name, "program.crn"}
