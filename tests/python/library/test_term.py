"""Terminal controls, key events, raw input and restoration."""

import os
import select
import subprocess
import sys
import time
from pathlib import Path

import pytest
from programs import run

if sys.platform != "win32":
    import pty
    import termios


def test_redirected_output_is_plain(folder: Path):
    """Pipes receive neither colors nor cursor controls."""
    program = folder / "plain.crn"
    program.write_text(
        """from std.term import Screen, bold, clear_screen, move_to, red, size


def main():
    with Screen():
        move_to(1, 2) or stop
        clear_screen() or stop
        print(bold(red("failed")), size())
""",
        encoding="utf-8",
    )
    code, text, why = run(program, FORCE_COLOR="1")
    assert code == 0, why
    assert text == "failed None\n"


def terminal(program: Path, keys: bytes, **env: str) -> tuple[int, bytes]:
    """Sends keys after raw mode is active and checks restoration at exit."""
    master, slave = pty.openpty()
    before = termios.tcgetattr(slave)
    variables = {**os.environ, "TERM": "xterm", "NO_COLOR": "", **env}
    command = [sys.executable, "-m", "carnelian", "run", str(program)]
    child = subprocess.Popen(
        command, stdin=slave, stdout=slave, stderr=subprocess.PIPE, env=variables
    )
    try:
        deadline = time.monotonic() + 90
        text = bytearray()
        while b"ready" not in text:
            if child.poll() is not None:
                pytest.fail(child.stderr.read().decode())
            assert time.monotonic() < deadline, "screen did not open"
            if select.select([master], [], [], 0.1)[0]:
                text.extend(os.read(master, 4096))
        assert not termios.tcgetattr(slave)[3] & (termios.ICANON | termios.ECHO)
        os.write(master, keys)
        child.wait(timeout=10)
        assert termios.tcgetattr(slave) == before
        while select.select([master], [], [], 0)[0]:
            text.extend(os.read(master, 4096))
        assert b"\x1b[?25l" in text and b"\x1b[?25h" in text
        return child.returncode, bytes(text)
    finally:
        if child.poll() is None:
            child.kill()
            child.wait()
        os.close(master)
        os.close(slave)


@pytest.mark.skipif(sys.platform == "win32", reason="Unix PTY")
def test_screen_and_keys(folder: Path):
    """Reads keys without Enter and restores the previous display."""
    program = folder / "screen.crn"
    program.write_text(
        """from std.term import Screen, poll_key, read_key, red


def main() raises IoError:
    with Screen():
        assert (poll_key() or raise) is None
        print(red("ready"))
        print(read_key() or raise, read_key() or raise, read_key() or raise)
""",
        encoding="utf-8",
    )
    code, text = terminal(program, b"\x1b[Aq\r")
    assert code == 0 and b"up q enter" in text
    assert b"\x1b[31mready\x1b[0m" in text
    code, text = terminal(program, b"\x1b[Aq\r", NO_COLOR="1")
    assert code == 0 and b"\x1b[31m" not in text
    code, _ = terminal(program, b"\x03")
    assert code == 130


@pytest.mark.skipif(sys.platform == "win32", reason="Unix PTY")
def test_screen_cooperates_with_interrupts(folder: Path):
    """Ctrl+C reaches the shared signal flag even when the program never reads a key."""
    program = folder / "watch.crn"
    program.write_text(
        """from std.signal import interrupted
from std.term import Screen
from std.time import sleep


def main():
    with Screen():
        assert not interrupted()
        print("ready")
        while not interrupted():
            sleep(0.01)
    print("finished")
""",
        encoding="utf-8",
    )
    code, text = terminal(program, b"\x03")
    assert code == 0 and b"finished" in text
