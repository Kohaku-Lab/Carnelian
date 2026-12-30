"""A Rust transport serves a Carnelian item API on loopback."""

import json
import os
import subprocess
from contextlib import contextmanager
from http.client import HTTPConnection
from pathlib import Path
from threading import Timer

from crates import cargo_build

PROJECT = Path(__file__).resolve().parents[1] / "projects" / "items"


@contextmanager
def service(binary: Path, folder: Path):
    """Run the service in a private data directory until the end of the test."""
    with subprocess.Popen([binary], cwd=folder, stdout=subprocess.PIPE, text=True) as process:
        deadline = Timer(15, process.kill)
        deadline.start()
        try:
            host, port = process.stdout.readline().strip().split(":")
            assert host == "127.0.0.1"
            connection = HTTPConnection(host, int(port), timeout=5)
            try:
                yield connection
            finally:
                connection.close()
        finally:
            deadline.cancel()
            process.kill()


def request(client: HTTPConnection, path: str, status: int, body: str | None = None):
    """Read the JSON returned for a GET or POST and verify its response status."""
    data = body.encode() if body is not None else None
    client.request(
        "GET" if body is None else "POST", path, data, {"Content-Type": "application/json"}
    )
    reply = client.getresponse()
    assert reply.getheader("Content-Type") == "application/json"
    value = json.loads(reply.read())
    assert reply.status == status, value
    return value


def test_items(tmp_path: Path):
    """Verify routing, rejected input, on-disk data and a restart on the same store."""
    binary = cargo_build(PROJECT) / ("items.exe" if os.name == "nt" else "items")
    tea = {"id": 1, "name": "茶"}
    cup = {"id": 2, "name": "cup"}
    with service(binary, tmp_path) as client:
        assert request(client, "/items", 200) == []
        assert request(client, "/items", 201, '{"name":" 茶 "}') == tea
        assert request(client, "/items/1", 200) == tea
        error = request(client, "/items", 400, '{"name":')
        assert "Invalid item JSON" in error and "line 1" in error
        assert "name" in request(client, "/items", 400, "{}")
        assert "empty" in request(client, "/items", 400, '{"name":"  "}')
        assert request(client, "/items/2", 404) == "Item not found"
        assert request(client, "/other", 404) == "Item not found"
        assert "64 KiB" in request(client, "/items", 413, "x" * 65537)
        assert request(client, "/items", 201, '{"name":"cup"}') == cup

    assert json.loads((tmp_path / "items.json").read_bytes()) == [tea, cup]
    with service(binary, tmp_path) as client:
        assert request(client, "/items", 200) == [tea, cup]
        assert request(client, "/items/2", 200) == cup
