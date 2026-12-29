"""Other programs, digests, UUIDs and secrets, as the modules of Python have them."""

import contextlib
import hashlib
import hmac
import os
import secrets
import select
import struct
import subprocess
import sys
import time
import uuid
import zlib
from pathlib import Path

import pytest
from programs import lines

if sys.platform == "win32":
    fcntl = pty = termios = None
else:
    import fcntl
    import pty
    import termios


def _pty_run(
    program: Path, *, columns: int = 80, rows: int = 24, env: dict[str, str] | None = None
):
    """Runs a Carnelian program with stdin and stdout attached to one Unix PTY."""
    master, slave = pty.openpty()
    fcntl.ioctl(master, termios.TIOCSWINSZ, struct.pack("HHHH", rows, columns, 0, 0))
    variables = {**os.environ, **(env or {})}
    process = subprocess.Popen(
        [sys.executable, "-m", "carnelian", "run", str(program)],
        stdin=slave,
        stdout=slave,
        stderr=subprocess.PIPE,
        env=variables,
        close_fds=True,
    )
    os.close(slave)
    output = bytearray()
    deadline = time.monotonic() + 20
    try:
        while process.poll() is None:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                process.kill()
                process.wait()
                raise AssertionError("carnelian run did not finish within 20 seconds")
            ready, _, _ = select.select([master], [], [], min(0.1, remaining))
            if ready:
                try:
                    output.extend(os.read(master, 4096))
                except OSError:
                    break
        while True:
            ready, _, _ = select.select([master], [], [], 0.1)
            if not ready:
                break
            try:
                output.extend(os.read(master, 4096))
            except OSError:
                break
        why = process.stderr.read().decode() if process.stderr else ""
        return process.wait(), bytes(output), why
    finally:
        os.close(master)


def test_term_color_environment_rules(folder: Path):
    program = folder / "color.crn"
    program.write_text(
        "from std.term import color_enabled\n\n\ndef main():\n    print(color_enabled())\n",
        encoding="utf-8",
    )
    for variables, wanted in [
        ({"NO_COLOR": "", "FORCE_COLOR": "1", "CLICOLOR_FORCE": ""}, "True\n"),
        ({"NO_COLOR": "1", "FORCE_COLOR": "1", "CLICOLOR_FORCE": "1"}, "False\n"),
        ({"NO_COLOR": "", "FORCE_COLOR": "0", "CLICOLOR_FORCE": ""}, "False\n"),
        ({"NO_COLOR": "", "FORCE_COLOR": "", "CLICOLOR_FORCE": "0"}, "False\n"),
        ({"NO_COLOR": "", "FORCE_COLOR": "", "CLICOLOR_FORCE": "", "TERM": "dumb"}, "False\n"),
        ({"NO_COLOR": "", "FORCE_COLOR": "1", "CLICOLOR_FORCE": "", "TERM": "dumb"}, "True\n"),
    ]:
        ran = subprocess.run(
            [sys.executable, "-m", "carnelian", "run", str(program)],
            capture_output=True,
            env={**os.environ, **variables},
            check=False,
        )
        assert ran.returncode == 0, ran.stderr.decode()
        assert ran.stdout.decode() == wanted


@pytest.mark.skipif(sys.platform == "win32", reason="Unix PTYs are required")
def test_term_size_and_alternate_screen_bytes(folder: Path):
    size_program = folder / "size.crn"
    size_program.write_text(
        "from std.term import size\n\n\ndef main():\n    print(size())\n",
        encoding="utf-8",
    )
    code, output, why = _pty_run(size_program, columns=101, rows=37)
    assert code == 0, why
    assert b"(101, 37)" in output

    screen_program = folder / "screen.crn"
    screen_program.write_text(
        "from std.term import alternate_screen\n\n\ndef main():\n"
        "    with alternate_screen():\n        print('screen')\n",
        encoding="utf-8",
    )
    code, output, why = _pty_run(screen_program)
    assert code == 0, why
    assert b"\x1b[?1049h\x1b[?25l" in output
    assert b"\x1b[?25h\x1b[?1049l" in output


@pytest.mark.skipif(sys.platform == "win32", reason="Unix PTYs are required")
def test_term_color_enabled_on_a_pty(folder: Path):
    program = folder / "pty-color.crn"
    program.write_text(
        "from std.term import color_enabled\n\n\ndef main():\n    print(color_enabled())\n",
        encoding="utf-8",
    )
    for term, wanted in [("dumb", b"False"), ("xterm", b"True")]:
        code, output, why = _pty_run(
            program,
            env={"TERM": term, "NO_COLOR": "", "FORCE_COLOR": "", "CLICOLOR_FORCE": ""},
        )
        assert code == 0, why
        assert wanted in output


@pytest.mark.skipif(sys.platform == "win32", reason="Unix PTYs are required")
def test_term_raw_mode_changes_and_restores_pty(folder: Path):
    program = folder / "raw.crn"
    program.write_text(
        "from std.io import flush_stdout\nfrom std.term import poll_byte, raw_mode\n\n"
        "\ndef main() raises IoError:\n"
        "    with (raw_mode() or raise):\n"
        "        print('ready')\n"
        "        flush_stdout() or raise\n"
        "        poll_byte(10000) or raise\n",
        encoding="utf-8",
    )
    master, slave = pty.openpty()
    process = subprocess.Popen(
        [sys.executable, "-m", "carnelian", "run", str(program)],
        stdin=slave,
        stdout=slave,
        stderr=subprocess.PIPE,
        env={**os.environ, "TERM": "xterm"},
        close_fds=True,
    )
    original = termios.tcgetattr(slave)
    output = bytearray()
    try:
        deadline = time.monotonic() + 20
        while b"ready" not in output:
            remaining = deadline - time.monotonic()
            assert remaining > 0, "raw-mode child did not become ready within 20 seconds"
            ready, _, _ = select.select([master], [], [], min(0.2, remaining))
            if ready:
                try:
                    output.extend(os.read(master, 4096))
                except OSError:
                    break
        assert b"ready" in output
        current = termios.tcgetattr(slave)
        assert current[3] & termios.ICANON == 0
        assert current[3] & termios.ECHO == 0
        os.write(master, b"x")
        process.wait(timeout=20)
        assert process.returncode == 0
        restored = termios.tcgetattr(slave)
        assert restored == original

        drain_deadline = time.monotonic() + 2
        while time.monotonic() < drain_deadline:
            ready, _, _ = select.select([master], [], [], 0.2)
            if not ready:
                break
            try:
                output.extend(os.read(master, 4096))
            except OSError:
                break
    finally:
        if process.poll() is None:
            process.kill()
            process.wait()
        os.close(master)
        os.close(slave)


@pytest.mark.skipif(sys.platform == "win32", reason="Unix poll is required")
def test_term_poll_byte_pipe_and_eof(folder: Path):
    program = folder / "poll.crn"
    program.write_text(
        "from std.term import poll_byte\n\n\ndef main():\n"
        "    try:\n        one = poll_byte(1000)\n"
        "    except IoError:\n        return\n"
        "    try:\n        two = poll_byte(20)\n"
        "    except IoError:\n        return\n"
        "    try:\n        three = poll_byte(20)\n"
        "    except IoError:\n        return\n"
        "    print(one)\n    print(two)\n    print(three)\n",
        encoding="utf-8",
    )
    read, write = os.pipe()
    try:
        process = subprocess.Popen(
            [sys.executable, "-m", "carnelian", "run", str(program)],
            stdin=read,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            close_fds=True,
        )
        os.close(read)
        os.write(write, b"A")
        os.close(write)
        said, why = process.communicate(timeout=5)
    finally:
        for fd in (read, write):
            with contextlib.suppress(OSError):
                os.close(fd)
    assert process.returncode == 0, why.decode()
    assert said.decode().splitlines() == ["65", "None", "None"]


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
