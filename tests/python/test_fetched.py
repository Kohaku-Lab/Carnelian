"""A synchronous Rust host calls the async Carnelian HTTP client on loopback only."""

import json
import os
import subprocess
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread
from urllib.parse import urlsplit

from crates import cargo_build, environment

PROJECT = Path(__file__).resolve().parents[1] / "projects" / "fetched"


class Inventory(BaseHTTPRequestHandler):
    """A local shop that can fail on its second item."""

    protocol_version = "HTTP/1.1"

    def do_GET(self):
        """Serve stock counts or inject a status, syntax or type error."""
        self.server.seen.append(self.path)
        _, case, item = urlsplit(self.path).path.split("/")
        self.server.headers_seen.append((self.headers.get("Accept"), self.headers.get("X-Item")))
        count = {"tea": 7, "coffee": 4, "milk": 2}[item]
        status = 200
        if item == "coffee":
            if case == "status":
                status = 503
            if case == "type":
                count = "four"
        body = json.dumps({"item": item, "available": count}).encode()
        if case == "syntax" and item == "coffee":
            body = b'{"item":'

        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def test_fetched():
    """Verify both the client's response and the exact order of requests."""
    target = cargo_build(PROJECT, "--bin", "fetched")
    binary = target / ("fetched.exe" if os.name == "nt" else "fetched")
    env = environment() | {"NO_PROXY": "*", "no_proxy": "*"}
    cases = {"ok": "", "status": "503", "type": "invalid type", "syntax": "EOF", "proxy": ""}
    with ThreadingHTTPServer(("127.0.0.1", 0), Inventory) as http:
        thread = Thread(target=http.serve_forever, daemon=True)
        thread.start()
        try:
            for case, error in cases.items():
                http.seen = []
                http.headers_seen = []
                server = f"http://127.0.0.1:{http.server_port}"
                args = [f"{server}/{case}"]
                if case == "proxy":
                    args = ["http://127.0.0.1:1/proxy", server]
                ran = subprocess.run(
                    [binary, *args],
                    cwd=PROJECT,
                    env=env,
                    encoding="utf-8",
                    capture_output=True,
                    timeout=300,
                )
                items = ["tea", "coffee"] if error else ["tea", "coffee", "milk"]
                prefix = args[0] if case == "proxy" else f"/{case}"
                assert http.seen == [f"{prefix}/{item}" for item in items], ran.stderr
                assert http.headers_seen == [("application/json", item) for item in items]
                if error:
                    assert ran.returncode != 0 and error in ran.stderr, ran.stderr
                    expected = "tea 7\nHTTP 503\n" if case == "status" else "tea 7\n"
                    assert ran.stdout == expected
                else:
                    assert ran.returncode == 0, ran.stderr
                    assert ran.stdout == "tea 7\ncoffee 4\nmilk 2\ntotal 13\n"
        finally:
            http.shutdown()
            thread.join()
