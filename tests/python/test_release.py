"""What Python calls can release the lock while using constants and Rust packages."""

import subprocess
import sys
from pathlib import Path

import pytest
from crates import to_rust

CONSTANTS = """
export direct, through, defaulted, unknown, plain to python


class Player:
    hp: int


def seed() -> int:
    return Player(7).hp


def opaque() -> int:
    rust:
        8


SCORE = seed()
VIA = SCORE + 2
HIDDEN = opaque()


class Ranking:
    BEST = VIA + 1


def limit(n: int = SCORE) -> int:
    return n


def plain(n: int) -> int:
    return sum(i for i in range(n))


def direct(n: int) -> int:
    return plain(n) + SCORE


def through(n: int) -> int:
    return plain(n) + Ranking.BEST


def defaulted(n: int) -> int:
    return plain(n) + limit()


def unknown(n: int) -> int:
    return plain(n) + HIDDEN
"""

PACKAGES = """
from rust.std.iter import once

export plain, with_object, with_callback to python


class Item:
    n: int


def increment(n: int) -> int:
    return n + 1


def plain(n: int) -> int:
    for _a in once(n):
        pass
    return n


def with_object(n: int) -> int:
    for _a in once(Item(n)):
        pass
    return n


def with_callback(n: int) -> int:
    for _a in once(increment):
        pass
    return n
"""


@pytest.mark.parametrize("source", [CONSTANTS, PACKAGES], ids=["constants", "packages"])
def test_automatic_release(source: str, tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """Only the long function using plain data gives up the GIL automatically."""
    monkeypatch.setenv("CARNELIAN_STEPS", "1")
    path = tmp_path / "main.crn"
    path.write_text(source, encoding="utf-8")
    bodies = to_rust(path).split("fn call_")[1:]
    released = {part.split("(")[0] for part in bodies if ".detach(" in part.split("\n    }")[0]}
    assert released == {"plain"}


def test_required_release(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """Lazy reads of objects rule out an explicit request even when only numbers cross over."""
    monkeypatch.setenv("CARNELIAN_STEPS", "1")
    path = tmp_path / "main.crn"
    path.write_text(CONSTANTS.replace("to python", "to python(release_gil=True)"), encoding="utf-8")
    result = subprocess.run(
        [sys.executable, "-m", "carnelian", "check", path],
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    assert result.returncode != 0
    for name in ("direct", "through", "defaulted"):
        assert f"`{name}` uses a shared object" in result.stderr
    assert result.stderr.count("uses a shared object") == 3
