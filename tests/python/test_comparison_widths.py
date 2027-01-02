"""The precision of a numeric literal in a comparison, not an assignment or calculation."""

import struct
from pathlib import Path

import pytest
from crates import to_rust
from test_run import run


def single(value: float) -> float:
    """Round to the binary32 value used by the declared operand."""
    return struct.unpack("f", struct.pack("f", value))[0]


@pytest.mark.parametrize("width", ["f32", "f64"])
def test_direct_and_stored_floats(tmp_path: Path, width: str):
    text = """def main():
    x: f32 = 0.1
    y: f64 = 0.1
    other = 0.1
    print(x == 0.1, 0.1 == x, x > 0.1, x <= 0.1, 0.1 < x, 0.1 != x)
    print(y == 0.1, 0.1 == y, x == y, x == other, x - 0.1 == 0.0)
    print(x in [0.1, 1.0], x not in (0.1, 1.0), x in [other, other])
    print(0.1 < x < 0.2, x == 0.1 == x, x == 0.1 == y, y == 0.1 == x)
    print(0.1 == 0.10000000149011612)
"""
    x, y = single(0.1), 0.1
    other = x if width == "f32" else y
    code, out, error = run(tmp_path, text, "", "--float", width)
    assert code == 0, error
    assert out.splitlines() == [
        "True True False True False False",
        f"True True {x == y} {x == other} {x - other == 0.0}",
        f"True False {x in [other, other]}",
        "False True False False",
        str(other == x),
    ]


@pytest.mark.parametrize("width", ["f32", "f64"])
def test_single_evaluation_in_chains_and_cases(tmp_path: Path, width: str):
    text = """def fetch() -> f32:
    print("seen")
    return -0.1


def probe() -> bool:
    match fetch():
        case -0.1 as value:
            return value < 0.0
        case _:
            return False


def main():
    x: f32 = -0.1
    print(-0.1 == fetch() == -0.1)
    print(x != -0.1 == fetch())
    print(probe())
"""
    code, out, error = run(tmp_path, text, "", "--float", width)
    assert code == 0 and out == "seen\nTrue\nFalse\nseen\nTrue\n", error


@pytest.mark.parametrize("width", ["i32", "i64", "bigint"])
def test_large_integer_literal_positions(tmp_path: Path, width: str):
    text = """def main():
    n: bigint = 18446744073709551616
    d: dict[bigint, str] = {18446744073709551616: "found"}
    print(n == 18446744073709551616, 0x10000000000000000 == n)
    print(-18446744073709551616 < n, 18446744073709551616 <= n <= 18446744073709551616)
    print(18446744073709551616 in d, d[18446744073709551616])
    print(n in [0, 18446744073709551616], n not in (18446744073709551616, 0))
    print(n in {18446744073709551616}, n in {18446744073709551616: "key"})
    small: u8 = 255
    print(small < 300, -1 < small, small + 1)
"""
    code, out, error = run(tmp_path, text, "", "--int", width)
    assert code == 0, error
    assert out.splitlines() == [
        "True True",
        "True True",
        "True found",
        "True False",
        "True True",
        "True True 256",
    ]


def test_integer_limits_in_comparisons(tmp_path: Path):
    """Both orders of each comparison retain the named endpoints, including unsigned zero."""
    functions, calls, expected = [], [], []
    widths = ["i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64", "usize"]
    for width in widths:
        signed = width.startswith("i")
        bits = 32 if width == "usize" else int(width[1:])
        high = (1 << (bits - signed)) - 1
        low = -high - 1 if signed else 0
        functions.append(f"""def limits_{width}(n: {width}):
    print(n >= {low}, n < {low}, {low} <= n, {low} > n)
    print(n <= {high}, n > {high}, {high} >= n, {high} < n)
""")
        calls.append(f"    limits_{width}(1)")
        expected.extend(["True False True False"] * 2)

    text = "\n\n".join(functions) + "\n\ndef main():\n" + "\n".join(calls) + "\n"
    code, out, error = run(tmp_path, text)
    assert code == 0 and out.splitlines() == expected, error
    rust = to_rust(tmp_path / "main.crn")
    for width in widths:
        assert f"{width}::MIN" in rust
        assert (f"{width}::MAX" in rust) == (width != "usize")


def test_literal_rounding_determines_redundancy(tmp_path: Path):
    text = """def main():
    x: f32 = 0.1
    match x:
        case 0.1:
            print(1)
        case 0.10000000149011612:
            print(2)
        case _:
            print(3)
"""
    code, _, error = run(tmp_path, text)
    assert code == 1 and ":6:14: type: the cases above take everything" in error, error
    code, out, error = run(tmp_path, text.replace("x: f32", "x: f64"), "", "--float", "f32")
    assert code == 0 and out == "1\n", error
