"""Ordered, fallible futures returned by stream mappers."""

import os
import subprocess
from pathlib import Path

import pytest
from crates import cargo_build, to_rust
from test_crate_workers import refused

MANIFEST = """[package]
name = "ordered-jobs"
version = "0.0.0"
edition = "2021"

[workspace]

[dependencies]
futures-util = "=0.3.34"
tokio = { version = "=1.55.1", features = ["rt", "time"] }
"""

WORK = """from rust.futures_util.stream import iter, StreamExt, TryStreamExt
from rust.std.time import Duration
from rust.tokio.time import sleep


def prepare(name: str) -> str:
    print("arg", name)
    return name


async def get(name: str) -> str raise IoError:
    print("start", name)
    await sleep(Duration.from_millis(2))
    if name == "missing":
        return read_text(name) or raise
    return name


async def main():
    names = ["a", "b", "c"]
"""
MAP = "    jobs = iter(names).map(lambda name: get(prepare(name)))\n"
COLLECT = """    values: list[str] = await jobs.buffered(2).try_collect() or stop
    print(values)
"""


@pytest.fixture
def stream(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """Use real StreamExt traits, but no external service."""
    (tmp_path / "src").mkdir()
    (tmp_path / "src/main.rs").write_text("fn main() {}")
    (tmp_path / "Cargo.toml").write_text(MANIFEST)
    subprocess.run(["cargo", "fetch", "--quiet"], cwd=tmp_path, check=True)
    monkeypatch.setenv("CARGO_NET_OFFLINE", "true")
    return tmp_path


def execute(stream: Path, source: str) -> subprocess.CompletedProcess:
    """Type-check, compile and run the complete program with a time bound."""
    main = stream / "main.crn"
    main.write_text(source, encoding="utf-8")
    (stream / "src/main.rs").write_text(to_rust(main), encoding="utf-8")
    folder = cargo_build(stream, "--offline")
    binary = "ordered-jobs.exe" if os.name == "nt" else "ordered-jobs"
    return subprocess.run([folder / binary], cwd=stream, capture_output=True, timeout=8)


def test_buffered_arguments(stream: Path):
    """The first two arguments run before either future, not when the mapper is created."""
    ran = execute(stream, WORK + MAP + '    print("mapped")\n' + COLLECT)
    assert ran.returncode == 0, ran.stderr
    assert ran.stdout.splitlines() == [
        b"mapped",
        b"arg a",
        b"arg b",
        b"start a",
        b"start b",
        b"arg c",
        b"start c",
        b"['a', 'b', 'c']",
    ]
    bad = WORK.replace('["a", "b", "c"]', '["missing", "b", "c"]')
    ran = execute(stream, bad + MAP + COLLECT)
    assert ran.returncode and ran.stderr
    assert ran.stdout.splitlines() == [b"arg missing", b"arg b", b"start missing", b"start b"]


def test_only_a_direct_mapper_result(stream: Path):
    """A generic map, an unconsumed adapter and a local variable cannot store a future."""
    refused(stream, WORK + MAP, "stream consumer")
    refused(stream, WORK + MAP + "    plain = jobs.collect()\n", "stream consumer")
    refused(stream, WORK + '    job = get("a")\n', "needs `await`")
    refused(stream, WORK + MAP.replace("get(prepare(name))", "[get(name)]") + COLLECT, "lambda")
    refused(stream, WORK + MAP + COLLECT.replace("(2)", "(0)"), "positive worker count")
    window = WORK + MAP + "    window = jobs.buffered(2)\n"
    once = COLLECT.replace("jobs.buffered(2)", "window")
    refused(stream, window + once + once.replace("values", "more"), "uses up the `Buffered`")
    refused(
        stream,
        WORK.replace("get(name: str)", "get(name: own str)") + MAP + COLLECT,
        "read-only inputs",
    )
    closed = WORK.replace(
        "    await sleep(Duration.from_millis(2))",
        "    try:\n        await sleep(Duration.from_millis(2))\n"
        '    finally:\n        print("cleanup")',
    )
    refused(stream, closed + MAP + COLLECT, "without running its cleanup")
