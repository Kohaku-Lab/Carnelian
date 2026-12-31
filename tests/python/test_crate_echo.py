"""Borrowed byte buffers and independent Tokio streams across cooperative waits."""

import subprocess
from pathlib import Path

import pytest
from test_crate_workers import binaries, project, refused

PRELUDE = """from rust.bytes import BytesMut
from rust.tokio.io import AsyncReadExt, AsyncWriteExt, DuplexStream, duplex


"""


def test_two_client_echo(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """The two half-closed clients receive complete replies including multibyte text."""
    folder = project(tmp_path, "two_client_echo", monkeypatch)
    hand, made = binaries(folder, "two-client-echo")
    rust = (folder / "made.rs").read_text(encoding="utf-8")
    echo = rust.split("pub async fn echo(", 1)[1].split("pub async fn serve(", 1)[0]
    assert "AsyncReadExt::read(" in echo and "AsyncWriteExt::write_all(" in echo
    assert ".to_vec()" not in echo and ".clone()" not in echo and "Mutex" not in echo
    for binary in (hand, made):
        result = subprocess.run([binary], capture_output=True, timeout=12, check=True)
        assert result.stdout.decode().splitlines() == ["green tea", "café noir"]
        assert result.stderr == b""


def test_buffer_views(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """Reads overwrite initialized bytes, buffer reads append, and named slices keep their value."""
    folder = project(tmp_path, "two_client_echo", monkeypatch)
    (folder / "main.crn").write_text(
        PRELUDE + """async def main():
    writer, reader = duplex(32)
    await writer.write_all(b"abcd") or stop
    empty = BytesMut.with_capacity(8)
    zero = await reader.read(empty) or stop
    assert zero == 0 and empty.len() == 0
    data = BytesMut.zeroed(4)
    count = await reader.read(data) or stop
    assert count == 4
    saved = data[:count]
    data.truncate(2)
    assert data[:count] == b"ab"
    await writer.write_all(b"Y") or stop
    first = await reader.read_buf(data) or stop
    await writer.write_all(b"Z") or stop
    second = await reader.read_buf(data) or stop
    assert first == 1 and second == 1
    assert data[-3:] == b"bYZ"
    assert data[::-1] == b"ZYba"
    await writer.write_all(b"42") or stop
    length = await reader.read(data) or stop
    assert length == 2
    assert data[:] == b"42YZ"
    assert saved == b"abcd"
    print(count, first, second, length)
""",
        encoding="utf-8",
    )
    _, made = binaries(folder, "two-client-echo")
    assert subprocess.check_output([made], timeout=10).strip() == b"4 1 1 2"


def test_io_cancellation(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """Cancellation releases a pending read before finally mutates the same buffer."""
    folder = project(tmp_path, "two_client_echo", monkeypatch)
    (folder / "main.crn").write_text(
        PRELUDE + """class Failed(Exception):
    pass


async def fail() raise Failed:
    raise Failed()


async def wait(stream: own DuplexStream) raise IoError:
    data = BytesMut.zeroed(4)
    try:
        count = await stream.read(data) or raise
        print("unexpected", count)
    finally:
        data.truncate(1)
        print("closed", data.len())


async def main():
    writer, reader = duplex(8)
    try:
        together:
            await wait(reader) or raise
            await fail() or raise
    except Failed:
        print("cancelled")
    except IoError:
        print("unexpected error")
    await writer.shutdown() or stop
""",
        encoding="utf-8",
    )
    _, made = binaries(folder, "two-client-echo")
    assert subprocess.check_output([made], timeout=10).splitlines() == [b"closed 1", b"cancelled"]


def test_io_conflicts(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """Readers cannot share a mutable destination or a stream across jobs."""
    folder = project(tmp_path, "two_client_echo", monkeypatch)
    code = PRELUDE + """async def main():
    left, right = duplex(8)
    data = BytesMut.zeroed(4)
    other = BytesMut.zeroed(4)
    alias = data
    together:
        first = await left.read(data) or stop
        second = await {second} or stop
    print(first, second)
"""
    for second in ("right.read(alias)", "left.read(other)", "right.read_buf(data)"):
        refused(folder, code.format(second=second), "both use")
    refused(
        folder,
        PRELUDE + """async def main():
    left, right = duplex(8)
    data = b"abcd"
    print(await left.read(data) or stop)
""",
        "BytesMut",
    )
    refused(
        folder,
        PRELUDE + """async def main():
    left, right = duplex(8)
    data = b"abcd"
    print(await left.read_buf(data) or stop)
""",
        "bytes is immutable",
    )
    refused(
        folder,
        PRELUDE + """from rust.std.io import IoSliceMut


def main():
    data = BytesMut.zeroed(8)
    view = IoSliceMut(data)
    data.truncate(2)
    print(view[:1])
""",
        "exclusive borrow",
    )


def test_accepted_streams(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """An accepted stream can move out of a named pair once, not once through each alias."""
    folder = project(tmp_path, "two_client_echo", monkeypatch)
    source = folder / "main.crn"
    named = source.read_text(encoding="utf-8").replace(
        "first, _ = await listener.accept() or raise",
        "pair = await listener.accept() or raise\n    first, _ = pair",
    )
    second = "second, _ = await listener.accept() or raise"
    refused(folder, named.replace(second, "second, _ = pair"), "given away")
    refused(folder, named.replace(second, "second = first"), "given away")
    source.write_text(named, encoding="utf-8")
    _, made = binaries(folder, "two-client-echo")
    assert subprocess.check_output([made], timeout=12, encoding="utf-8").splitlines() == [
        "green tea",
        "café noir",
    ]


def test_concurrent_reads(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """Raw I/O futures complete before their counts are converted and the buffers reused."""
    folder = project(tmp_path, "two_client_echo", monkeypatch)
    (folder / "main.crn").write_text(
        PRELUDE + """async def main():
    writer, reader = duplex(8)
    writer2, reader2 = duplex(8)
    await writer.write_all(b"one") or stop
    await writer2.write_all(b"two") or stop
    a = BytesMut.zeroed(4)
    b = BytesMut.zeroed(4)
    together:
        first = await reader.read(a) or stop
        second = await reader2.read(b) or stop
    assert a[:first] == b"one"
    assert b[:second] == b"two"
    await writer.write_all(b"b") or stop
    await writer2.write_all(b"a") or stop
    together:
        new_first = await reader.read(b) or stop
        new_second = await reader2.read(a) or stop
    assert b[:new_first] == b"b" and a[:new_second] == b"a"
    print(first, second, new_first, new_second)
""",
        encoding="utf-8",
    )
    _, made = binaries(folder, "two-client-echo")
    assert subprocess.check_output([made], timeout=10).strip() == b"3 3 1 1"
