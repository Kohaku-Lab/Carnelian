"""Other programs, digests, UUIDs and secrets, as the modules of Python have them."""

import hashlib
import hmac
import os
import secrets
import select
import signal
import subprocess
import sys
import uuid
import zlib
from collections.abc import Iterator
from contextlib import contextmanager, suppress
from pathlib import Path

import pytest
from programs import lines


def _readline(child: subprocess.Popen[str], timeout: float = 20) -> str:
    """Read one child line with a deadline so a failed program cannot hang pytest."""
    assert child.stdout is not None
    ready, _, _ = select.select([child.stdout], [], [], timeout)
    assert ready, "the Carnelian child did not produce its next line"
    return child.stdout.readline().strip()


@contextmanager
def _signal_child(program: Path, handler: object) -> Iterator[subprocess.Popen[str]]:
    """Run a Carnelian program in its own session and kill its whole process group on exit."""
    child = subprocess.Popen(
        [sys.executable, "-m", "carnelian", "run", str(program)],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        start_new_session=True,
        preexec_fn=lambda: signal.signal(signal.SIGINT, handler),
    )
    try:
        yield child
    finally:
        if child.poll() is None:
            with suppress(ProcessLookupError):
                os.killpg(child.pid, signal.SIGKILL)
            child.wait(timeout=5)


PROCESS = """
from std.process import ProcessError, run


def main():
    for argv, given, extra_val, use_cwd in CASES:
        env_map = {"CARN_EXTRA": extra_val} if extra_val != "" else None
        where = WORK_DIR if use_cwd else None
        out = run(argv, input=given, cwd=where, env=env_map) or stop
        print(out.code, out.stdout.hex(), out.stderr.hex())
        print((out.stdout_text() or stop).replace("\\n", "|"))
        print((out.stderr_text() or stop).replace("\\n", "|"))
        try:
            out.check()
            print("ok")
        except ProcessError as error:
            print(f"err:{error.code}:{error.stderr.hex()}")
"""


def test_process_runs_as_in_python(folder: Path):
    py = sys.executable
    echo_args = "import sys; print('|'.join(sys.argv[1:]))"
    echo_io = (
        "import os, sys; "
        "data = sys.stdin.buffer.read(); "
        "sys.stdout.buffer.write(data + b'\\n' + os.environ.get('CARN_EXTRA', '').encode()); "
        "sys.stderr.buffer.write(b'note:' + data)"
    )
    print_cwd = "import os; print(os.getcwd())"
    fail_code = "import sys; sys.stderr.write('failed\\n'); sys.exit(7)"
    neg_code = "import sys; sys.stderr.write('neg\\n'); sys.exit(-1)"

    cases = [
        ([py, "-c", echo_args, "a b", 'c"d', "e'f", "g;h|i"], b"", "", False),
        ([py, "-c", echo_io], b"hello world", "extra-value", False),
        ([py, "-c", print_cwd], b"", "", True),
        ([py, "-c", fail_code], b"", "", False),
        ([py, "-c", neg_code], b"", "", False),
    ]

    wanted = []
    for argv, given, extra_val, use_cwd in cases:
        env_map = {**os.environ, "CARN_EXTRA": extra_val} if extra_val else None
        where = str(folder) if use_cwd else None
        ran = subprocess.run(argv, input=given, cwd=where, env=env_map, capture_output=True)
        wanted.append(f"{ran.returncode} {ran.stdout.hex()} {ran.stderr.hex()}")
        for stream in (ran.stdout, ran.stderr):
            text = stream.decode().replace("\r\n", "\n").replace("\r", "\n")
            wanted.append(text.replace("\n", "|"))
        wanted.append("ok" if ran.returncode == 0 else f"err:{ran.returncode}:{ran.stderr.hex()}")

    assert lines(folder, PROCESS, cases=cases, work_dir=str(folder)) == wanted


HASHLIB = """
from std.hashlib import Sha256, crc32, file_sha256, hmac_sha256, md5, sha1, sha256, sha512


def _make(length: int) -> bytes:
    return bytes([(at * 37 + 13) % 256 for at in range(length)])


def main():
    for size in SIZES:
        data = _make(size)
        key = _make(size % 80)
        h = Sha256()
        for at in range(0, len(data), 17):
            h.update(data[at : at + 17])
        assert h.digest() == sha256(data).digest()
        print(
            md5(data).hexdigest(),
            sha1(data).hexdigest(),
            sha256(data).hexdigest(),
            sha512(data).hexdigest(),
            hmac_sha256(key, data).hexdigest(),
            crc32(data),
        )
    print((file_sha256(SAMPLE) or stop).hexdigest())
"""


def test_hashlib_matches_python(folder: Path):
    sizes = [0, 1, 55, 56, 63, 64, 65, 111, 112, 127, 128, 129, 150_000]
    sample_data = bytes((at * 37 + 13) % 256 for at in range(150_000))
    sample_path = folder / "sample.bin"
    sample_path.write_bytes(sample_data)

    wanted = []
    for size in sizes:
        data = bytes((at * 37 + 13) % 256 for at in range(size))
        key = bytes((at * 37 + 13) % 256 for at in range(size % 80))
        wanted.append(
            " ".join(
                [
                    hashlib.md5(data).hexdigest(),
                    hashlib.sha1(data).hexdigest(),
                    hashlib.sha256(data).hexdigest(),
                    hashlib.sha512(data).hexdigest(),
                    hmac.new(key, data, hashlib.sha256).hexdigest(),
                    str(zlib.crc32(data)),
                ]
            )
        )
    wanted.append(hashlib.sha256(sample_data).hexdigest())
    assert lines(folder, HASHLIB, sizes=sizes, sample=str(sample_path)) == wanted


UUID = """
from std.uuid import (
    UuidError,
    namespace_dns,
    namespace_oid,
    namespace_url,
    namespace_x500,
    parse_uuid,
    uuid5,
)


def main():
    namespaces = [namespace_dns(), namespace_url(), namespace_oid(), namespace_x500()]
    for ns in namespaces:
        for name in NAMES:
            u = uuid5(ns, name)
            print(str(u), u.hex(), u.version())
    for text in TEXTS:
        try:
            u = parse_uuid(text)
            print(str(u), u.version())
        except UuidError:
            print("wrong")
"""


def test_uuid_matches_python(folder: Path):
    names = ["", "python.org", "https://example.com/a?b=1", "café", "a" * 200]
    texts = [
        "550e8400-e29b-41d4-a716-446655440000",
        "550E8400-E29B-41D4-A716-446655440000",
        "550e8400e29b41d4a716446655440000",
        "{550e8400-e29b-41d4-a716-446655440000}",
        "urn:uuid:550e8400-e29b-41d4-a716-446655440000",
        "00000000-0000-0000-0000-000000000000",
        "not-a-uuid",
        "550e8400-e29b-41d4-a716-44665544000g",
    ]
    namespaces = [uuid.NAMESPACE_DNS, uuid.NAMESPACE_URL, uuid.NAMESPACE_OID, uuid.NAMESPACE_X500]

    wanted = []
    for ns in namespaces:
        for name in names:
            u = uuid.uuid5(ns, name)
            wanted.append(f"{u} {u.hex} {u.version}")
    for text in texts:
        try:
            u = uuid.UUID(text)
            wanted.append(f"{u} {u.version}")
        except ValueError:
            wanted.append("wrong")
    assert lines(folder, UUID, names=names, texts=texts) == wanted


SECRETS = """
from std.secrets import compare_digest, token_bytes, token_hex, token_urlsafe


def main():
    for size in SIZES:
        print(
            len(token_bytes(size) or stop),
            len(token_hex(size) or stop),
            len(token_urlsafe(size) or stop),
        )
    for left, right in PAIRS:
        print(compare_digest(left, right))
"""


def test_secrets_matches_python(folder: Path):
    sizes = [0, 1, 2, 3, 4, 15, 16, 32, 64]
    pairs = [
        (b"", b""),
        (b"abc", b"abc"),
        (b"abc", b"abd"),
        (b"abc", b"ab"),
        (b"\x00\xff", b"\x00\xff"),
        (b"\x00\xff", b"\x00\xfe"),
    ]
    wanted = [
        f"{len(secrets.token_bytes(s))} {len(secrets.token_hex(s))} {len(secrets.token_urlsafe(s))}"
        for s in sizes
    ]
    wanted += [str(secrets.compare_digest(left, right)) for left, right in pairs]
    assert lines(folder, SECRETS, sizes=sizes, pairs=pairs) == wanted


@pytest.mark.skipif(sys.platform == "win32", reason="SIGINT process-group tests require Unix")
def test_interrupt_guard_catches_sigint_and_runs_cleanup(folder: Path):
    """A real SIGINT reaches a guard and its cleanup runs before the process exits."""
    program = folder / "guard_cleanup.crn"
    program.write_text(
        """
from std.io import flush_stdout
from std.signal import InterruptGuard, interrupted
from std.time import sleep


def main() raises IoError:
    with InterruptGuard():
        print("ready")
        flush_stdout() or raise
        try:
            while not interrupted():
                sleep(0.01)
        finally:
            print("cleanup")
    print("clean")
    flush_stdout() or raise
""".lstrip(),
        encoding="utf-8",
    )
    with _signal_child(program, signal.SIG_IGN) as child:
        assert _readline(child) == "ready"
        os.killpg(child.pid, signal.SIGINT)
        said, why = child.communicate(timeout=5)
        assert child.returncode == 0, why
        assert said.splitlines() == ["cleanup", "clean"]


@pytest.mark.skipif(sys.platform == "win32", reason="SIGINT process-group tests require Unix")
def test_clear_interrupt_allows_a_second_sigint(folder: Path):
    """Clearing the flag leaves the handler installed for another interrupt."""
    program = folder / "second_sigint.crn"
    program.write_text(
        """
from std.io import flush_stdout
from std.signal import InterruptGuard, clear_interrupt, interrupted
from std.time import sleep


def main() raises IoError:
    with InterruptGuard():
        print("ready")
        flush_stdout() or raise
        while not interrupted():
            sleep(0.01)
        clear_interrupt()
        print("cleared")
        flush_stdout() or raise
        while not interrupted():
            sleep(0.01)
        print("second")
    flush_stdout() or raise
""".lstrip(),
        encoding="utf-8",
    )
    with _signal_child(program, signal.SIG_IGN) as child:
        assert _readline(child) == "ready"
        os.killpg(child.pid, signal.SIGINT)
        assert _readline(child) == "cleared"
        os.killpg(child.pid, signal.SIGINT)
        said, why = child.communicate(timeout=5)
        assert child.returncode == 0, why
        assert said.splitlines() == ["second"]


@pytest.mark.skipif(sys.platform == "win32", reason="SIGINT process-group tests require Unix")
def test_nested_interrupt_guards_keep_the_outer_handler(folder: Path):
    """Leaving an inner guard keeps the outer guard ready for another SIGINT."""
    program = folder / "nested_guards.crn"
    program.write_text(
        """
from std.io import flush_stdout
from std.signal import InterruptGuard, clear_interrupt, interrupted
from std.time import sleep


def main() raises IoError:
    with InterruptGuard():
        print("ready")
        flush_stdout() or raise
        with InterruptGuard():
            while not interrupted():
                sleep(0.01)
        clear_interrupt()
        print("inner-exited")
        flush_stdout() or raise
        while not interrupted():
            sleep(0.01)
        print("outer-caught")
    flush_stdout() or raise
""".lstrip(),
        encoding="utf-8",
    )
    with _signal_child(program, signal.SIG_IGN) as child:
        assert _readline(child) == "ready"
        os.killpg(child.pid, signal.SIGINT)
        assert _readline(child) == "inner-exited"
        os.killpg(child.pid, signal.SIGINT)
        said, why = child.communicate(timeout=5)
        assert child.returncode == 0, why
        assert said.splitlines() == ["outer-caught"]


@pytest.mark.skipif(sys.platform == "win32", reason="SIGINT process-group tests require Unix")
def test_interrupt_guard_restores_after_exception(folder: Path):
    """A guard restores the default SIGINT handler when an exception leaves its block."""
    program = folder / "guard_exception.crn"
    program.write_text(
        """
from std.io import flush_stdout
from std.signal import InterruptGuard, interrupted
from std.time import sleep


class GuardError(Exception):
    pass


def main() raises IoError:
    try:
        with InterruptGuard():
            raise GuardError()
    except GuardError:
        pass
    assert not interrupted()
    print("restored")
    flush_stdout() or raise
    sleep(30)
    print("survived")
    flush_stdout() or raise
""".lstrip(),
        encoding="utf-8",
    )
    with _signal_child(program, signal.SIG_DFL) as child:
        assert _readline(child) == "restored"
        os.killpg(child.pid, signal.SIGINT)
        said, why = child.communicate(timeout=5)
        assert said == "", said
        assert child.returncode == -signal.SIGINT, why


@pytest.mark.skipif(sys.platform == "win32", reason="SIGINT process-group tests require Unix")
def test_watch_interrupt_survives_a_guard(folder: Path):
    """A persistent watcher continues catching SIGINT after a guard exits."""
    program = folder / "persistent_watch.crn"
    program.write_text(
        """
from std.io import flush_stdout
from std.signal import InterruptGuard, interrupted, watch_interrupt
from std.time import sleep


def main() raises IoError:
    watch_interrupt()
    with InterruptGuard():
        pass
    print("ready")
    flush_stdout() or raise
    while not interrupted():
        sleep(0.01)
    print("caught")
    flush_stdout() or raise
""".lstrip(),
        encoding="utf-8",
    )
    with _signal_child(program, signal.SIG_IGN) as child:
        assert _readline(child) == "ready"
        os.killpg(child.pid, signal.SIGINT)
        said, why = child.communicate(timeout=5)
        assert child.returncode == 0, why
        assert said.splitlines() == ["caught"]


@pytest.mark.skipif(sys.platform == "win32", reason="SIGINT process-group tests require Unix")
def test_interrupt_guard_restores_sigint_default_handler(folder: Path):
    """SIGINT after the last guard exits uses the child's original default handler."""
    program = folder / "restored_default.crn"
    program.write_text(
        """
from std.io import flush_stdout
from std.signal import InterruptGuard
from std.time import sleep


def main() raises IoError:
    with InterruptGuard():
        pass
    print("restored")
    flush_stdout() or raise
    sleep(30)
    print("survived")
    flush_stdout() or raise
""".lstrip(),
        encoding="utf-8",
    )
    with _signal_child(program, signal.SIG_DFL) as child:
        assert _readline(child) == "restored"
        os.killpg(child.pid, signal.SIGINT)
        said, why = child.communicate(timeout=5)
        assert said == "", said
        assert child.returncode == -signal.SIGINT, why
