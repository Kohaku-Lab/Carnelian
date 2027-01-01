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


TASKS = """from rust.std.string import String
from rust.tokio import spawn


async def main():
    word = String()
    async def read() -> str:
        word.push_str("a")
        return str(word)
"""


def test_local_async_handoff(folder: Path):
    """Direct waits share the original destination before its final handoff."""
    source = folder / "main.crn"
    source.write_text(
        TASKS + """    print(await read())
    print(await read())
    job = spawn(read())
    print(await job or stop)
""",
        encoding="utf-8",
    )
    (folder / "made.rs").write_text(to_rust(source), encoding="utf-8")
    target = cargo_build(folder, "--offline", "--bins")
    name = "future-name.exe" if os.name == "nt" else "future-name"
    result = subprocess.run([target / name], text=True, capture_output=True, timeout=10, check=True)
    assert not result.stderr and result.stdout.splitlines() == ["a", "aa", "aaa"]


def test_local_async_rejections(folder: Path):
    """A task consumes the declaration and captured values at spawn, not at definition."""
    start = TASKS + "    job = spawn(read())\n"
    for action in ("print(str(word))", "print(await read())", "other = spawn(read())"):
        refused(folder, start + f"    {action}\n", "given to a task on line 10")
    refused(folder, TASKS + "    copy = read\n", "cannot be stored")
    refused(folder, TASKS + "    pending = read()\n", "needs `await`")
    branch = TASKS + "    if word.is_empty():\n        job = spawn(read())\n    print(str(word))\n"
    refused(folder, branch, "given to a task on line 11")
    raises = TASKS.replace("-> str:", "-> str raise IoError:").replace(
        "return str(word)", "return read_text(str(word)) or raise"
    )
    refused(folder, raises + "    job = spawn(read())\n", "two results")


def test_spawn_cannot_skip_cleanup_or_send_local_handles(folder: Path):
    """The future body matters even when it takes and returns only numbers."""
    source = """from rust.tokio import spawn
from rust.tokio.time import sleep
from rust.std.time import Duration


async def main():
    async def worker() -> int:
        values = [42]
        await sleep(Duration.from_millis(1))
        return values[0]
    job = spawn(worker())
    print(await job or stop)
"""
    refused(folder, source, "cannot cross threads while this task waits")
    cleanup = source.replace(
        "        await sleep(Duration.from_millis(1))",
        "        try:\n            await sleep(Duration.from_millis(1))\n"
        '        finally:\n            print("closed")',
    )
    refused(folder, cleanup, "an aborted task cannot run this cleanup")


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
