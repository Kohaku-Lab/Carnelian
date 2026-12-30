"""Run the page checker against a local release, without an external web service."""

import json
import os
import subprocess
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

PROGRAM = Path(__file__).resolve().parents[2] / "examples/showcases/page_check/main.crn"


def test_page_check(tmp_path: Path):
    """Check the request order, team reports and exit status, including a failed page."""
    visits = []
    next_page = threading.Event()
    concurrent = False

    class Pages(BaseHTTPRequestHandler):
        """Serve two released pages and a page under maintenance."""

        def do_GET(self):
            """Record one visit and serve UTF-8 text, even on a failed request."""
            nonlocal concurrent
            visits.append(self.path)
            if self.path == "/home":
                concurrent = next_page.wait(0.2)
            else:
                next_page.set()
            self.send_response(503 if self.path == "/help" else 200)
            self.send_header("Content-Type", "text/plain; charset=utf-8")
            self.end_headers()
            self.wfile.write("Tea, coffee and 茶".encode())

    def check(rows: str, output: str = "report.json"):
        """Start the actual command with a fresh CSV in the test directory."""
        visits.clear()
        next_page.clear()
        (tmp_path / "pages.csv").write_text("team,name,url,expected\n" + rows, encoding="utf-8")
        return subprocess.run(
            [sys.executable, "-m", "carnelian", "run", PROGRAM, "pages.csv", output],
            cwd=tmp_path,
            env={**os.environ, "NO_PROXY": "127.0.0.1", "no_proxy": "127.0.0.1"},
            capture_output=True,
            encoding="utf-8",
        )

    with ThreadingHTTPServer(("127.0.0.1", 0), Pages) as server:
        thread = threading.Thread(target=server.serve_forever)
        thread.start()
        try:
            url = f"http://127.0.0.1:{server.server_port}"
            home = f'shop,Home,{url}/home,"Tea, coffee"\n'
            report = tmp_path / "report.json"
            bad = check(home + "incomplete\n")
            assert bad.returncode == 1 and not visits and not report.exists()

            same = check(home, "./pages.csv")
            assert same.returncode == 1 and "separate file" in same.stderr and not visits

            ran = check(home + f"docs,Help,{url}/help,Tea\nshop,Menu,{url}/menu,Milk\n")
            assert ran.returncode == 1 and "3 pages checked, 2 failed" in ran.stdout
            assert visits == ["/home", "/help", "/menu"] and not concurrent
            assert json.loads(report.read_text(encoding="utf-8")) == {
                "shop": [
                    {"name": "Home", "status": "ok"},
                    {"name": "Menu", "status": "missing text"},
                ],
                "docs": [{"name": "Help", "status": "request failed"}],
            }

            passed = check(f"shop,Menu,{url}/menu,茶\n")
            assert passed.returncode == 0, passed.stderr
            assert visits == ["/menu"]
            assert json.loads(report.read_text(encoding="utf-8")) == {
                "shop": [{"name": "Menu", "status": "ok"}]
            }
        finally:
            server.shutdown()
            thread.join()
