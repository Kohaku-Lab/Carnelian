"""Run the page checker against a site on this machine."""

import json
import os
import subprocess
import sys
import tempfile
import threading
from collections.abc import Iterator
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import pytest

PROGRAM = Path(__file__).resolve().parents[2] / "examples/showcases/page_check/main.crn"


@pytest.fixture
def folder() -> Iterator[Path]:
    """An empty folder that is gone after the test."""
    with tempfile.TemporaryDirectory() as made:
        yield Path(made)


class Pages(BaseHTTPRequestHandler):
    """A site whose help page is down."""

    def do_GET(self):
        """Answers every page with the same text."""
        self.send_response(503 if self.path == "/help" else 200)
        self.send_header("Content-Type", "text/plain; charset=utf-8")
        self.end_headers()
        self.wfile.write("Tea, coffee and 茶".encode())


def check(folder: Path, rows: str) -> subprocess.CompletedProcess[str]:
    """Runs the program on the given rows."""
    (folder / "pages.csv").write_text("team,name,url,expected\n" + rows, encoding="utf-8")
    return subprocess.run(
        [sys.executable, "-m", "carnelian", "run", PROGRAM, "pages.csv", "report.json"],
        cwd=folder,
        env={**os.environ, "NO_PROXY": "127.0.0.1"},
        capture_output=True,
        encoding="utf-8",
    )


def test_request_ownership(folder: Path):
    """A fresh request per iteration works. A spent name and a live alias do not."""
    source = folder / "requests.crn"

    def run(program: str):
        source.write_text(program, encoding="utf-8")
        return subprocess.run(
            [sys.executable, "-m", "carnelian", "run", source],
            cwd=folder,
            env={**os.environ, "NO_PROXY": "127.0.0.1"},
            capture_output=True,
            encoding="utf-8",
        )

    with ThreadingHTTPServer(("127.0.0.1", 0), Pages) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        program = f"""from rust.reqwest import Client


async def main():
    client = Client()
    for i in range(2):
        request = client.get("http://127.0.0.1:{server.server_port}/home")
        reply = await request.send() or stop
        checked = reply.error_for_status() or stop
        print(i, await checked.text() or stop)
"""
        try:
            fresh = run(program)
            assert fresh.returncode == 0, fresh.stderr
            assert fresh.stdout.splitlines() == ["0 Tea, coffee and 茶", "1 Tea, coffee and 茶"]
            reused = run(program + "        print(reply.status())\n")
            assert reused.returncode == 1 and "`reply`" in reused.stderr, reused.stderr
            assert "E0382" not in reused.stderr
            another = program.replace("reply =", "other = request\n        reply =")
            unused = run(another)
            assert unused.returncode == 0, unused.stderr
            assert unused.stdout == fresh.stdout
            alias = run(another + "        again = await other.send() or stop\n")
            assert alias.returncode == 1 and "requests.crn:12:" in alias.stderr, alias.stderr
            assert "`other` may already have been given away" in alias.stderr, alias.stderr
        finally:
            server.shutdown()


def test_page_check(folder: Path):
    """A page that is down and one without its text are both reported, by team."""
    with ThreadingHTTPServer(("127.0.0.1", 0), Pages) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        url = f"http://127.0.0.1:{server.server_port}"
        home = f'shop,Home,{url}/home,"Tea, coffee"\n'

        bad = check(folder, home + "incomplete\n")
        assert bad.returncode == 1 and "line 3" in bad.stderr, bad.stderr
        assert not (folder / "report.json").exists()

        ran = check(folder, home + f"docs,Help,{url}/help,Tea\nshop,Menu,{url}/menu,Milk\n")
        assert ran.returncode == 1 and "3 pages checked, 2 failed" in ran.stdout, ran.stderr
        assert json.loads((folder / "report.json").read_text(encoding="utf-8")) == {
            "shop": [
                {"name": "Home", "status": "ok"},
                {"name": "Menu", "status": "missing text"},
            ],
            "docs": [{"name": "Help", "status": "request failed"}],
        }

        passed = check(folder, f"shop,Menu,{url}/menu,茶\n")
        assert passed.returncode == 0, passed.stderr
        server.shutdown()
