"""A sized destination accepts arithmetic from the same width, with one checked write."""

import math
import struct
from pathlib import Path

import pytest
from test_run import run


def test_calculate_then_store(tmp_path: Path):
    """Arguments, return values, fields, a list and a custom setter all keep their width."""
    program = """class Box:
    value: f32

    def __setitem__(mutable self, key: int, value: f32):
        self.value = value

    def __getitem__(self, key: int) -> f32:
        return self.value


def half(x: f32) -> f32:
    return x / 2


def read(x: f32) -> float:
    print(x)
    return x


def mark(x: f32) -> f32:
    print("mark", x)
    return x


def main():
    x: f32 = 6.0
    a: f32 = (mark(x) + mark(x)) / 2.0
    b = Box(half(x) + 1)
    b.value = x + x
    xs: list[f32] = [b.value / 2, 2 * a]
    xs[1] = xs[0] / 2
    b[0] = a * 2
    print(xs, b.value, read(2.0 + x))
    xs[0] /= 2
    b[0] /= 2
    print(xs[0], b[0])
    n: f32 = 16777216.0
    difference: f32 = (n + 1) - n
    print(n + 1, difference)
"""
    assert run(tmp_path, program) == (
        0,
        "mark 6.0\nmark 6.0\n8.0\n[6.0, 3.0] 12.0 8.0\n3.0 6.0\n16777217.0 1.0\n",
        "",
    )


def test_integer_width_and_functions(tmp_path: Path):
    """Integer operations and their corresponding builtins store only the final result."""
    program = """def four(x: i32) -> i32:
    return x + x + 2


def pair(x: i16) -> tuple[i16, i16]:
    return divmod(x, 3)


def main():
    n: i16 = -7
    a: i16 = n // 3
    b: i16 = n % 3
    c: i16 = abs(n)
    d: i16 = pow(n, 2)
    e: i16 = (c << 2) | 1
    xs: list[i16] = [n, c, e]
    total: i16 = sum(xs)
    print(four(1), pair(n), a, b, c, d, e, total)
    count: u8 = 2
    out: list[u8] = []
    out.append(count + 1)
    print(out)
    p: f32 = 1.25
    q: f32 = round(p, 1)
    r: f32 = p ** 2
    print(q, r)
"""
    rounded = struct.unpack("f", struct.pack("f", round(1.25, 1)))[0]
    expected = f"4 (-3, 2) -3 2 7 49 29 29\n[3]\n{rounded} 1.5625\n"
    assert run(tmp_path, program) == (0, expected, "")


@pytest.mark.parametrize(
    "value",
    [
        "x / n",
        "x + f64(2)",
        "x + y",
        "x * 0.1",
        "x + 16777217",
        "x + 9007199254740993",
        "x + float(2)",
        "(x + 2) / n",
        "wide",
        "1.0 + 2.0",
    ],
)
def test_no_implicit_narrowing_of_wider_inputs(tmp_path: Path, value: str):
    """A computed value stored in an ordinary float loses the original operand width."""
    program = f"""def mix(x: f32, y: float, n: int) -> f32:
    wide = x / 2
    return {value}
"""
    code, out, err = run(tmp_path, program)
    assert code == 1 and not out and "this is float" in err, err


def test_integer_mixed_width(tmp_path: Path):
    """Neither a variable of a different width nor an out-of-range literal authorizes a write."""
    code, out, err = run(
        tmp_path,
        """def mixed(x: i16, y: i32) -> i16:
    return x + y


def large(x: i16) -> i16:
    return x + 32768
""",
    )
    assert code == 1 and not out and err.count("this is int") == 2, err


@pytest.mark.parametrize(
    ("line", "why"),
    [
        ("print(f32(big))", "does not fit into f32"),
        ("a: f32 = x + x", "does not fit into f32"),
        ("x *= 2", "does not fit into f32"),
        ("xs[0] *= 2", "does not fit into f32"),
        ("xs[0] = x + x", "does not fit into f32"),
        ("m: i32 = n + 1", "does not fit"),
    ],
)
def test_checked_range(tmp_path: Path, line: str, why: str):
    """Each checked narrowing stops on its own source line, before the next effect."""
    program = f"""def main():
    big = 1e39
    x: f32 = 3e38
    xs: list[f32] = [x]
    n: i32 = 2147483647
    print("before")
    {line}
    print("after")
"""
    code, out, err = run(tmp_path, program)
    assert code != 0 and out == "before\n" and why in err and "main.crn:7" in err, err


def test_float_special_values(tmp_path: Path):
    """An infinite arithmetic result, a NaN and signed underflow are not conversion overflow."""
    program = """from std.math import nan


def single(n: float) -> f32:
    return f32(n)


def main():
    print(single(1e308 * 2.0), single(-1e308 * 2.0), single(nan), single(-1e-100))
"""
    assert run(tmp_path, program) == (0, f"{math.inf} {-math.inf} {math.nan} -0.0\n", "")
