"""Programs in `tests/corpus/steps`, made by their steps: Python and Rust print the same."""

import asyncio
import contextlib
import io
import os
import subprocess
import sys
from pathlib import Path

import pytest
from as_python import as_python

STEPS = Path(__file__).resolve().parents[1] / "corpus" / "steps"
PROGRAMS = [
    one for one in sorted(STEPS.glob("*.crn")) if "def main():" in one.read_text(encoding="utf-8")
]


@pytest.mark.parametrize("program", PROGRAMS, ids=lambda program: program.stem)
def test_it_prints_what_python_prints(program: Path, fixed_folder: Path):
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", program],
        capture_output=True,
        encoding="utf-8",
        env={**os.environ, "CARNELIAN_STEPS": "1"},
        cwd=fixed_folder,
        check=False,
    )

    said = io.StringIO()
    with contextlib.redirect_stdout(said):
        done = as_python(program.read_text(encoding="utf-8")).main()
        if done is not None:
            asyncio.run(done)
    assert ran.returncode == 0, ran.stderr
    assert len(ran.stdout.splitlines()) > 1
    assert ran.stdout.splitlines() == said.getvalue().splitlines()


ASSERTS = """
class Point:
    x: int


def check(which: int, n: int, xs: list[int], p: Point, word: str):
    if which == 0:
        assert n > 5
    elif which == 1:
        assert n in xs
    elif which == 2:
        assert n not in [n, 2]
    elif which == 3:
        assert p == Point(4)
    elif which == 4:
        assert word == "{b}"
    elif which == 5:
        assert word == "b", "words {" + word
    elif which == 6:
        assert n > 9 and n > 0
    elif which == 7:
        assert not xs


def main():
    check(WHICH, 3, [1, 2], Point(3), "a")
"""


def test_an_assert_shows_what_it_compared(tmp_path: Path, fixed_folder: Path):
    program = tmp_path / "asserts.crn"

    said = []
    for which in range(8):
        program.write_text(ASSERTS.replace("WHICH", str(which)), encoding="utf-8")
        ran = subprocess.run(
            [sys.executable, "-m", "carnelian", "run", program],
            capture_output=True,
            encoding="utf-8",
            env={**os.environ, "CARNELIAN_STEPS": "1"},
            cwd=fixed_folder,
            check=False,
        )
        assert ran.returncode != 0
        said.append(ran.stderr.rpartition("asserts.crn:")[2].splitlines())

    assert said == [
        ["8: assert n > 5", "  left = 3, right = 5"],
        ["10: assert n in xs", "  left = 3, right = [1, 2]"],
        ["12: assert n not in [n, 2]", "  left = 3, right = [3, 2]"],
        ["14: assert p == Point(4)", "  left = Point(x=3), right = Point(x=4)"],
        ['16: assert word == "{b}"', "  left = 'a', right = '{b}'"],
        ["18: words {a"],
        ["20: assert n > 9 and n > 0"],
        ["22: assert not xs"],
    ]
