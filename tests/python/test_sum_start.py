"""Seeded sums consume their source only after the starting value is ready."""

import subprocess
import sys
from pathlib import Path

from test_run import run


def test_numeric_initial_values(tmp_path: Path):
    """The initial value participates in every addition and determines the empty sum."""
    program = """def note(n: int) -> int:
    print(n)
    return n


def main():
    print(sum((note(i) for i in range(note(3))), start=note(9)))
    print(sum([note(i) for i in range(note(3))], note(9)))
    print(sum([1, 2], 0.5), sum([], -0.0))
    print(sum([1.0, -1e16], 1e16), sum([1e16, 1.0, -1e16], 0.0))
    print(sum([1, 2], bigint(2) ** 100))
    print(sum([bigint(3), bigint(4)], 9))
"""
    expected = subprocess.check_output(
        [sys.executable, "-c", "bigint = int\n" + program + "\nmain()"], encoding="utf-8"
    )
    assert run(tmp_path, program) == (0, expected, "")


def test_initial_value_widens_like_each_item(tmp_path: Path):
    """A fixed-width starting value goes through the usual numeric conversions."""
    program = """def main():
    xs: list[i32] = [i32(1), i32(2)]
    print(sum(xs, i32(5)), sum(xs, start=f32(0.5)), sum([], i32(-7)))
"""
    assert run(tmp_path, program) == (0, "8 3.5 -7\n", "")


def test_seed_is_a_number(tmp_path: Path):
    """Numeric addition cannot begin with a string."""
    code, out, err = run(tmp_path, 'def main():\n    print(sum([1, 2], ""))\n')
    assert code == 1 and not out and "starting value" in err
