"""Split stream and broadcast contracts with a Rust host for generated async functions."""

import os
import shutil
import subprocess
from pathlib import Path

import pytest
from crates import cargo_build, to_rust
from test_crate_workers import PROJECTS, refused


@pytest.fixture
def socket_parts(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A copy of the socket example with its Cargo dependencies available offline."""
    folder = shutil.copytree(PROJECTS / "socket_parts", tmp_path / "socket_parts")
    subprocess.run(["cargo", "fetch", "--quiet"], cwd=folder, check=True)
    monkeypatch.setenv("CARGO_NET_OFFLINE", "true")
    return folder


@pytest.mark.parametrize("named", [False, True])
def test_exchange(socket_parts: Path, named: bool):
    """Axum accepts the worker, and an ignored receiver cannot make a send succeed."""
    source = socket_parts / "main.crn"
    if named:
        original = "        except NoReaders:\n            raise\n"
        nested = """        except NoReaders as first:
            try:
                raise first
            except SendError as second:
                raise second
"""
        program = source.read_text(encoding="utf-8")
        assert original in program
        source.write_text(program.replace(original, nested), encoding="utf-8")

    made = to_rust(source)
    (socket_parts / "made.rs").write_text(made, encoding="utf-8")
    target = cargo_build(socket_parts, "--offline", "--bins")
    name = "socket-parts.exe" if os.name == "nt" else "socket-parts"
    result = subprocess.run([target / name], text=True, capture_output=True, timeout=10, check=True)
    assert not result.stderr
    assert result.stdout.splitlines() == ["channel closed", "lagged", "after"]


def test_incompatible_sends(socket_parts: Path):
    """Each local catch must receive one unambiguous concrete type, even on re-raise."""
    source = (socket_parts / "main.crn").read_text(encoding="utf-8")
    bad = source.replace(
        '        try:\n            room.send("before")',
        "        count, _ = channel[int](1)\n        count.send(1)\n"
        '        try:\n            room.send("before")',
    )
    refused(socket_parts, bad, "could be")


def test_wrong_frame(socket_parts: Path):
    """The writer accepts WebSocket messages, not raw strings or arbitrary text inputs."""
    source = (socket_parts / "main.crn").read_text(encoding="utf-8")
    refused(socket_parts, source.replace('Message.Text("ready")', '"ready"'), "Message")
    refused(socket_parts, source.replace('Message.Text("ready")', "Message.Text(42)"), "Utf8Bytes")
    refused(socket_parts, source.replace("SinkExt, StreamExt, ", "SinkExt, "), "split")
