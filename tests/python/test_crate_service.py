"""Owned Axum extractors and logging in a configured delivery service."""

import os
import shutil
import subprocess
from concurrent.futures import ThreadPoolExecutor
from http.client import HTTPConnection
from pathlib import Path
from urllib.parse import urlencode

import pytest
from test_crate_workers import PROJECTS, binaries, refused


@pytest.fixture
def service(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A local copy, built without the network once cargo has its crates."""
    folder = shutil.copytree(PROJECTS / "delivery_clock", tmp_path / "delivery_clock")
    subprocess.run(["cargo", "fetch", "--quiet"], cwd=folder, check=True)
    monkeypatch.setenv("CARGO_NET_OFFLINE", "true")
    return folder


def requests(program: Path, settings: Path, level: str):
    """Run the service and collect all responses and diagnostics."""
    env = dict(os.environ, RUST_LOG=level, RUST_LOG_STYLE="never")
    server = subprocess.Popen(
        [program, settings], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True
    )
    results = []
    try:
        assert server.stdout is not None
        with ThreadPoolExecutor(max_workers=1) as pool:
            try:
                address = pool.submit(server.stdout.readline).result(timeout=10).strip()
            except TimeoutError:
                server.terminate()
                raise
        assert address.startswith("127.0.0.1:")
        for stamp in ("2026-12-31T23:55:00Z", "2028-03-01T01:20:00+02:00", "yesterday"):
            client = HTTPConnection(address, timeout=5)
            try:
                client.request("GET", "/estimate?" + urlencode({"at": stamp}))
                response = client.getresponse()
                assert response.status == 200
                results.append(response.read().decode())
            finally:
                client.close()
    finally:
        server.terminate()
        _, errors = server.communicate(timeout=10)
    return results, errors.splitlines()


def test_delivery(service: Path):
    """The hand-written service and generated code agree across date and time zone changes."""
    alternate = service / "alternate.toml"
    alternate.write_text(
        'address = "127.0.0.1:0"\nname = "Bakery"\nminutes = 5\n', encoding="utf-8"
    )
    for program in binaries(service, "delivery-clock"):
        lines, logs = requests(program, service / "service.toml", "info")
        assert lines == ["2027-01-01 00:30 UTC", "2028-02-29 23:55 UTC", "invalid order time"]
        assert len(logs) == 2
        assert all(
            "INFO" in line and line.endswith(f"Market due {stamp}")
            for line, stamp in zip(logs, lines[:2], strict=True)
        )
        lines, logs = requests(program, alternate, "off")
        assert lines == ["2027-01-01 00:00 UTC", "2028-02-29 23:25 UTC", "invalid order time"]
        assert not logs


def test_level(service: Path):
    """A log argument is evaluated exactly once even with logging disabled; braces are literal."""
    source = """from rust.env_logger import init
from rust.log import info as note


def info() -> str:
    print("called")
    return "{name} {}"


def main():
    init()
    note(info())
"""
    (service / "main.crn").write_text(source, encoding="utf-8")
    _, made = binaries(service, "delivery-clock")
    for level in ("info", "off"):
        env = dict(os.environ, RUST_LOG=level, RUST_LOG_STYLE="never")
        run = subprocess.run(
            [made], env=env, text=True, capture_output=True, check=True, timeout=10
        )
        assert run.stdout.splitlines() == ["called"]
        if level == "off":
            assert not run.stderr
        else:
            assert "INFO" in run.stderr and run.stderr.rstrip().endswith("{name} {}")
    refused(service, source.replace("note(info())", "note(42)"), "str")


def test_extractors(service: Path):
    """A query needs deserialization and inferred state does not override a declared type."""
    source = (service / "main.crn").read_text(encoding="utf-8")
    plain = source.replace("@derive(Deserialize)\nclass Order", "class Order")
    refused(service, plain, "query `Order` needs `Deserialize`")
    other = source.replace(
        "app = Router().route", "router: Router[int] = Router()\n    app = router.route"
    )
    refused(service, other, "does not match the state")
    local = source.replace("    minutes: int", "    minutes: int\n    places: list[str]")
    refused(service, local, "cannot travel in a request")
    wait = source.replace(
        "async def estimate", "async def pause() -> int:\n    return 42\n\n\nasync def estimate"
    )
    refused(
        service,
        wait.replace("    return text", "    await pause()\n    return text"),
        "across `await`",
    )


def test_shared_router(service: Path):
    """An earlier stateless route shares the state of the rest of the chain."""
    file = service / "main.crn"
    source = file.read_text(encoding="utf-8")
    both = source.replace(
        "async def estimate", 'async def health() -> str:\n    return "ok"\n\n\nasync def estimate'
    )
    file.write_text(
        both.replace("Router().route", 'Router().route("/health", get(health)).route'),
        encoding="utf-8",
    )
    _, made = binaries(service, "delivery-clock")
    lines, _ = requests(made, service / "service.toml", "info")
    assert lines[1] == "2028-02-29 23:55 UTC"
