"""Alternate spellings of statements and calls with the same meaning in Python."""

import subprocess
import sys
from pathlib import Path

from test_run import run


def matches_python(folder: Path, program: str) -> None:
    """The two implementations print the same lines and finish normally."""
    python = subprocess.check_output([sys.executable, "-c", program + "\nmain()\n"], text=True)
    assert run(folder, program) == (0, python, "")


def test_inline_body(tmp_path: Path):
    """Functions, methods and inner functions accept one simple statement as a body."""
    program = """def step(x: int) -> int: return x + 1


class Counter:
    def next(self, x: int) -> int: return step(x)


def main():
    def twice(x: int) -> int: return step(step(x))
    print(Counter().next(3), twice(3))
"""
    matches_python(tmp_path, program)
    code, _, error = run(tmp_path, program.replace("return x + 1", "if x: return x + 1"))
    assert code == 1 and "main.crn:1:" in error and "syntax:" in error, error
