"""`carnelian format`: like Black where Python has the same words, and careful with files."""

import subprocess
import sys
import tempfile
from collections.abc import Iterator
from pathlib import Path

import black
import pytest

ROOT = Path(__file__).parents[2]
BLACK = black.Mode(line_length=100)


@pytest.fixture
def folder() -> Iterator[Path]:
    """An empty folder."""
    with tempfile.TemporaryDirectory() as folder:
        yield Path(folder)


def carnelian(folder: Path, *args: str) -> subprocess.CompletedProcess[str]:
    """Runs the command."""
    command = [sys.executable, "-m", "carnelian", *args]
    return subprocess.run(command, cwd=folder, capture_output=True, encoding="utf-8", check=False)


def as_black_does(text: str) -> str | None:
    """What Black makes of a program, if it reads it."""
    try:
        return black.format_str(text, mode=BLACK)
    except black.InvalidInput:
        return None


def said_of(path: Path) -> str:
    """What the compiler says of a program that is wrong on purpose."""
    said = path.with_name("expected.txt")
    return said.read_text(encoding="utf-8") if "rejected" in path.parts else ""


def test_what_is_also_python_looks_as_black_has_it(folder: Path):
    expected = {}
    for path in [*ROOT.glob("examples/**/*.crn"), *ROOT.glob("tests/corpus/**/*.crn")]:
        text = path.read_text(encoding="utf-8")
        made = as_black_does(text)
        if made is not None and "syntax:" not in said_of(path):
            name = "__".join(path.relative_to(ROOT).parts)
            (folder / name).write_text(text, encoding="utf-8")
            expected[name] = made

    assert len(expected) > 50
    ran = carnelian(folder, "format", *expected)
    assert ran.returncode == 0, ran.stderr
    for name, made in expected.items():
        assert (folder / name).read_text(encoding="utf-8") == made, name


def test_long_lines_look_as_black_has_them(folder: Path):
    text = (ROOT / "tests/corpus/layout/long/main.crn").read_text(encoding="utf-8")
    (folder / "long.crn").write_text(text, encoding="utf-8")
    assert carnelian(folder, "format", "long.crn").returncode == 0
    assert (folder / "long.crn").read_text(encoding="utf-8") == as_black_does(text)


def test_check_changes_nothing(folder: Path):
    (folder / "good.crn").write_text("x = 1\n", encoding="utf-8")
    (folder / "bad.crn").write_text("x=1\n", encoding="utf-8")
    ran = carnelian(folder, "format", "--check", "good.crn", "bad.crn")
    assert (ran.returncode, ran.stdout) == (1, "bad.crn would change\n")
    assert (folder / "bad.crn").read_text(encoding="utf-8") == "x=1\n"

    assert carnelian(folder, "format", "good.crn", "bad.crn").stdout == "bad.crn\n"
    assert carnelian(folder, "format", "--check", "good.crn", "bad.crn").returncode == 0


def test_a_file_with_a_mistake_stays_and_the_others_do_not(folder: Path):
    (folder / "wrong.crn").write_text("def f(:\n", encoding="utf-8")
    (folder / "right.crn").write_text("x=1\n", encoding="utf-8")
    ran = carnelian(folder, "format", "wrong.crn", "right.crn")
    assert ran.returncode == 1 and "wrong.crn:1:7: syntax:" in ran.stderr
    assert (folder / "wrong.crn").read_text(encoding="utf-8") == "def f(:\n"
    assert (folder / "right.crn").read_text(encoding="utf-8") == "x = 1\n"


def test_line_ends_stay(folder: Path):
    (folder / "ends.crn").write_bytes(b"x=1\r\ny=2\r\n")
    carnelian(folder, "format", "ends.crn")
    assert (folder / "ends.crn").read_bytes() == b"x = 1\r\ny = 2\r\n"
