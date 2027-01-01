"""Decimal rounding of floats and integers against Python, including signed zeros."""

import math
import struct
import sys
from pathlib import Path

import pytest
from test_run import run


def bits(x: float) -> int:
    """The bits of a Python float as a signed 64-bit integer."""
    return struct.unpack(">q", struct.pack(">d", x))[0]


def test_the_bits_of_rounded_floats(tmp_path: Path):
    """Representable neighbours of ties and the extremes of binary64."""
    program = """def from_bits(raw: int) -> float:
    rust:
        f64::from_bits(raw as u64)


def to_bits(y: float) -> int:
    rust:
        y.to_bits() as i64


def show(raw: int, digits: int):
    print(to_bits(round(from_bits(raw), ndigits=digits)))


def main():
"""
    values = [0.0, -0.0, math.inf, -math.inf, math.nan, -math.nan, 5e-324, sys.float_info.max]
    for x in (2.675, -0.001, 1.125, -1.25, 3.5, 5.0, -15.0, 125.0, 5e23, 5e307):
        values.extend([math.nextafter(x, -math.inf), x, math.nextafter(x, math.inf)])
    expected = []
    for x in values:
        for n in (-309, -308, -24, -2, -1, 0, 1, 2, 3, 323, 324):
            try:
                expected.append(str(bits(round(x, n))))
            except OverflowError:
                continue
            program += f"    show({bits(x)}, {n})\n"
    code, out, err = run(tmp_path, program)
    assert code == 0, err
    assert out.splitlines() == expected


def test_round_keeps_integers_exact(tmp_path: Path):
    """Rounding to tens takes the even neighbour, including beyond float precision."""
    numbers = [0, -25, 35, -(2**63) + 9, 2**53 + 3, 2**63 - 9]
    program = f"""def main():
    for n in {numbers}:
        print(round(n, -1), round(n, 2))
    big = bigint(10) ** 100 + 15
    print(round(big, -1), round(-big, -1), round(big, -1000))
"""
    expected = [f"{round(n, -1)} {round(n, 2)}" for n in numbers]
    big = 10**100 + 15
    expected.append(f"{round(big, -1)} {round(-big, -1)} 0")
    code, out, err = run(tmp_path, program)
    assert code == 0, err
    assert out.splitlines() == expected


@pytest.mark.parametrize(
    "value", ["round(1.7976931348623157e308, -308)", "round(9223372036854775807, -19)"]
)
def test_round_stops_on_overflow(tmp_path: Path, value: str):
    """A result outside the original type cannot silently become infinity or wrap."""
    code, out, err = run(tmp_path, f"def main():\n    print({value})\n")
    assert code != 0 and not out and "rounded value" in err
