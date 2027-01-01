"""Widths and precisions computed while writing one field."""

import subprocess
import sys
from pathlib import Path

import pytest
from test_run import run

FIELDS = """def note(n: int) -> int:
    print(n)
    return n


def show(text: str, x: float, w: int, n: int):
    print(f"<{text:>{w}}>{x:{w}.{n}f}|{x:.{n}f}|{text!r:^{w + 2}}")
    print(f"{x:0{w}.{n}f} {x:>{w},.{n}f} {x:.{n}%}")
    print(f"{note(3):{note(6)}.{note(2)}f}{note(4)}")


def main():
    show("茶", -2.675, 8, 2)
    show("x", -0.0, 0, 0)
    print(f"{0.5:{999}.{99}f}")
"""


def test_bases_and_signs(tmp_path: Path):
    """The sign and base prefix precede the zeros, including at the lower int limit."""
    program = """def main():
    w = 12
    for n in [-9223372036854775808, -42, 0, 42]:
        print(f"{n:x} {n:X} {n:08x} {n:#o} {n:b} {n:+#08X} {n:0{w}o} {n:+}")
    big = bigint(2) ** 110 + 3
    print(f"{-big:#b} {big:+x} {big:#o}")
    print(f"{1.25:+} {-0.0:+.1f} {42:+#08x}")
"""
    expected = subprocess.check_output(
        [sys.executable, "-c", "bigint = int\n" + program + "\nmain()"], encoding="utf-8"
    )
    assert run(tmp_path, program) == (0, expected, "")


def test_significant_digits(tmp_path: Path):
    """Notation is chosen after rounding, including a carry into a new exponent."""
    program = """from std.math import inf, nan


def main():
    p = 2
    for x in [-0.0, 1.25, 2.675, 1e-4, 1e-5, 999999.5, 1e100, -inf, inf, nan]:
        print(f"{x:g} {x:.0g} {x:#{12}.{p}G} {x:.2e} {x:+.0E} {x:.{p}e}")
"""
    expected = subprocess.check_output(
        [sys.executable, "-c", program.replace("std.math", "math") + "\nmain()"], encoding="utf-8"
    )
    assert run(tmp_path, program) == (0, expected, "")


def test_computed_sizes_and_their_order(tmp_path: Path):
    """The sizes are evaluated once and before the next field."""
    expected = subprocess.check_output(
        [sys.executable, "-X", "utf8", "-c", FIELDS + "\nmain()"], encoding="utf-8"
    )
    assert run(tmp_path, FIELDS) == (0, expected, "")
    subprocess.run(
        [sys.executable, "-m", "carnelian", "format", "--check", "main.crn"],
        check=True,
        cwd=tmp_path,
    )


@pytest.mark.parametrize(
    ("field", "size", "why"),
    [("{w}", -5, "width must be 0 to 999"), (".{w}f", 100, "precision must be 0 to 99")],
)
def test_bad_size_stops_before_the_next_field(tmp_path: Path, field: str, size: int, why: str):
    """The stop names the field's line, the range and the offending value."""
    program = FIELDS.split("def show")[0] + (
        'def show(w: int):\n    print(f"{1.0:' + field + '}{note(4)}")\n\n\n'
        f"def main():\n    show({size})\n"
    )
    code, out, err = run(tmp_path, program)
    assert code != 0 and not out
    assert f"main.crn:7: the {why}, not {size}" in err


@pytest.mark.parametrize("prefix", ["", "0"])
def test_a_width_is_checked_before_the_precision(tmp_path: Path, prefix: str):
    """A bad width stops even before the evaluation of the precision."""
    program = FIELDS.split("def show")[0] + (
        'def show(w: int):\n    print(f"{1.23:' + prefix + '{w}.{note(100)}f}")\n\n\n'
        "def main():\n    show(-5)\n"
    )
    code, out, err = run(tmp_path, program)
    assert code != 0 and not out
    assert "the width must be 0 to 999, not -5" in err


@pytest.mark.parametrize("field", ["{2.5}", "{1000}", ".{100}f", "{1:{2}}"])
def test_sizes_are_bounded_integers(tmp_path: Path, field: str):
    """A wrong type, a literal out of range or a second format is a source error."""
    program = 'def main():\n    print(f"{1.0:' + field + '}")\n'
    code, out, err = run(tmp_path, program)
    assert code == 1 and not out and "main.crn:2:" in err
