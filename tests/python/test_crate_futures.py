"""Rust future names carry their output, error and ownership until the wait."""

import os
import subprocess
from pathlib import Path

import pytest
from crates import cargo_build, to_rust
from test_crate_workers import refused

MANIFEST = """[package]
name = "future-name"
version = "0.0.0"
edition = "2021"

[workspace]

[[bin]]
name = "future-name"
path = "made.rs"

[dependencies]
tokio = { version = "=1.55.1", features = ["macros", "rt", "sync", "time"] }
"""

HELPERS = """from rust.std.mem import drop
from rust.tokio.task import JoinHandle, JoinError
from rust.tokio.sync.oneshot import channel
from rust.tokio.sync.oneshot.error import RecvError


def start(word: str) -> own JoinHandle[str]:
    rust:
        let word = word.to_string();
        tokio::spawn(async move { word })


async def local() -> str:
    return "ready"


async def main():
    job = start("tea")
"""


@pytest.fixture
def folder(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """Build the example offline after fetching its pinned crate."""
    (tmp_path / "Cargo.toml").write_text(MANIFEST, encoding="utf-8")
    subprocess.run(["cargo", "fetch", "--quiet"], cwd=tmp_path, check=True)
    monkeypatch.setenv("CARGO_NET_OFFLINE", "true")
    return tmp_path


def test_named_futures(folder: Path):
    """Rust supplies two distinct Future implementations with different errors."""
    source = folder / "main.crn"
    source.write_text(
        HELPERS + """    second = start("milk")
    print(await second or stop)
    if job.is_finished():
        print(await job or stop)
    else:
        print(await job or stop)
    job = start("cancelled")
    job.abort()
    try:
        print(await job)
    except JoinError as failure:
        print(failure.is_cancelled())
    sender, reader = channel[int]()
    drop(sender)
    try:
        print(await reader)
    except RecvError:
        print("closed")
""",
        encoding="utf-8",
    )
    (folder / "made.rs").write_text(to_rust(source), encoding="utf-8")
    target = cargo_build(folder, "--offline", "--bins")
    name = "future-name.exe" if os.name == "nt" else "future-name"
    result = subprocess.run([target / name], text=True, capture_output=True, timeout=10, check=True)
    assert not result.stderr
    assert result.stdout.splitlines() == ["milk", "tea", "True", "closed"]


def test_consumption(folder: Path):
    """A second use on any reachable path would wait for a handle that is gone."""
    wait = "print(await job or stop)"
    for body in (
        f"{wait}\n    {wait}",
        f"other = job\n    {wait}\n    print(await other or stop)",
        f"if job.is_finished():\n        {wait}\n    {wait}",
        f"for i in range(2):\n        {wait}",
        f"try:\n        {wait}\n    finally:\n        job.abort()",
    ):
        refused(folder, HELPERS + "    " + body + "\n", "may already have been given away")
    refused(folder, HELPERS + "    print(await job)\n", "JoinError")
    refused(folder, HELPERS + "    n = 3\n    print(await n)\n", "not a Rust Future")
    refused(folder, HELPERS + "    held = local()\n", "needs `await`")
