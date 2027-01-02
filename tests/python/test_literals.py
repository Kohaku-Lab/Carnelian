"""Spelling numbers and quoted values, and applying unary operators to them."""

import struct
import subprocess
import sys
from pathlib import Path

import pytest
from crates import to_rust
from test_run import run

SAMPLE = r'''def once(n: int) -> int:
    print(n)
    return n


class Signs:
    def __pos__(self) -> str:
        return "plus"

    def __invert__(self) -> int:
        return 42


def main():
    print(00, 0_0, 0x_1f, 0B_1001, 0o_71, 1_200)
    print(.5, 5., .0_1E2, 5.e-1, 01.0, 01e+0_2)
    print(+once(3), ~once(2), ~2**3, 2**+3, ~~7, +-.5)
    print(~-9223372036854775808, +Signs(), ~Signs())
    big = bigint(2) ** 100
    print(~big, +big, ~u8(0), ~i32(-2), +i32(2))
    print(U"\U0001F600", "\N{snowman}", "\N{CJK UNIFIED IDEOGRAPH-4E00}")
    print(ord("\N{LF}"), ord("\N{HANGUL SYLLABLE GA}"), ord("\377"))
    print(ord("\a"), ord("\b"), ord("\f"), ord("\v"), ord("\012"))
    print(b"\377"[0], br"\377"[0], Rb"\n" == b"\\n", B"\x41" == b"A")
    print("a\
b", len(R"a\
b"))
    s = "ok"
    print(F"\N{SNOWMAN} {s=!s}", f"<{3!s:4}>", Rf"\n{s!s}", Fr"\{s}")
    print(f"""a
{s!s}""")
'''


def test_literal_values(tmp_path: Path):
    """The same values and evaluation order as Python, including the minimum integer."""
    reference = "u8 = i32 = bigint = int\n" + SAMPLE + "\nmain()"
    expected = subprocess.check_output(
        [sys.executable, "-X", "utf8", "-c", reference], encoding="utf-8"
    )
    assert run(tmp_path, SAMPLE) == (0, expected, "")


def test_fixed_integer_literals_keep_their_width(tmp_path: Path):
    """A known literal needs neither an intermediate integer nor a runtime range check."""
    text = """class State:
    step: i8 = 3


def step(n: i8 = -128) -> i8:
    return n


def main():
    maybe: u16 | None = 65535
    items: list[u8] = [0, 255]
    print(State().step, step(), step(127), maybe, items, i32(-3))
"""
    assert run(tmp_path, text) == (0, "3 -128 127 65535 [0, 255] -3\n", "")
    rust = to_rust(tmp_path / "main.crn")
    for literal in ("3_i8", "-128_i8", "127_i8", "65535_u16", "0_u8", "255_u8", "-3_i32"):
        assert literal in rust
    assert "crn::fit::<" not in rust


def test_fixed_integer_literal_outside_its_range(tmp_path: Path):
    """A value with a known width must fit even if the statement is never reached."""
    text = """def main():
    if False:
        low: u8 = -1
        high: i8 = 300
        print(low, high)
"""
    code, _, error = run(tmp_path, text)
    assert code == 1 and "-1 does not fit into u8" in error, error
    assert "300 does not fit into i8" in error


def test_an_integer_known_only_at_runtime_still_needs_a_check(tmp_path: Path):
    """Converting the parameter checks the value at the conversion's own line."""
    text = """def as_byte(n: int) -> u8:
    return u8(n)


def main():
    print(as_byte(3))
    print(as_byte(256))
"""
    code, output, error = run(tmp_path, text)
    assert code != 0 and output == "3\n" and "main.crn:2: 256 does not fit here" in error
    assert "crn::fit::<u8>" in to_rust(tmp_path / "main.crn")


def test_single_precision_literals_keep_the_checked_bits(tmp_path: Path):
    """Halfway cases round differently if the digits go through a stored f64 first."""
    text = """def show(x: f32):
    print(x)


def main():
    show(0.1)
    show(-0.0)
    show(-1e-50)
    show(1.401298464324817e-45)
    show(3.4028234663852886e38)
    show(1.0000000596046448)
    show(1.0000001788139343)
"""
    code, out, error = run(tmp_path, text)
    assert code == 0, error
    bits = [struct.pack(">f", float(value)).hex() for value in out.splitlines()]
    assert bits == [
        "3dcccccd",
        "80000000",
        "80000000",
        "00000001",
        "7f7fffff",
        "3f800001",
        "3f800001",
    ]
    rust = to_rust(tmp_path / "main.crn")
    assert "0.1_f32" in rust and "-0.0_f32" in rust and "1.0000001_f32" in rust
    assert "fit_float" not in rust


def test_single_precision_conversion_keeps_the_intermediate_double(tmp_path: Path):
    """The same decimals round to opposite sides after the explicit f64 intermediate."""
    text = """def show(x: f64):
    print(f32(x))


def main():
    show(1.0000000596046448)
    show(1.0000001788139343)
    show(1e39)
"""
    code, out, error = run(tmp_path, text)
    assert code != 0 and "main.crn:2:" in error and "does not fit into f32" in error
    assert [struct.pack(">f", float(x)).hex() for x in out.splitlines()] == ["3f800000", "3f800002"]
    assert "crn::fit_float(" in to_rust(tmp_path / "main.crn")


def test_single_precision_literals_outside_their_range(tmp_path: Path):
    """Finite overflow and an unrepresentable exponent are rejected before emission."""
    text = """def main():
    a: f32 = 1e39
    b: f32 = 1e500
    print(a, b)
"""
    code, _, error = run(tmp_path, text)
    assert code == 1 and "1e39 does not fit into f32" in error, error
    assert "this does not fit into float" in error


def test_dot_before_a_name(tmp_path: Path):
    """The complete exponent is part of a float, but a method name follows the integer."""
    program = """implement int:
    def is_even(self) -> bool:
        return self % 2 == 0


def main():
    print(5.e2, 5.is_even(), 5. if True else .5)
"""
    assert run(tmp_path, program) == (0, "500.0 False 5.0\n", "")


def test_raw_template(tmp_path: Path):
    """Raw templates retain backslashes on both sides of a value."""
    source = r"""def main():
    a = rt"\n{1}"
    b = Tr"{2}\t"
    print(a.strings[0], b.strings[1], a.values[0], b.values[0])
"""
    assert run(tmp_path, source) == (0, "\\n \\t 1 2\n", "")


@pytest.mark.parametrize(
    ("value", "reason"),
    [
        ("01", "start with zero"),
        ("0_1", "start with zero"),
        ("1_000_", "between digits"),
        ("1__0", "between digits"),
        ("1.5_", "between digits"),
        ("0x1_", "between digits"),
        ("0b__10", "between digits"),
        ("5._0", "between digits"),
        (".5e+_2", "between digits"),
        ("5e+", "exponent needs digits"),
        ("1j", "not supported yet"),
        ('+"a"', "works with"),
        ("~1.0", "works with"),
        (r'"\U0001F60"', "8 hexadecimal digits"),
        (r'"\U00110000"', "U+10FFFF"),
        (r'"\udfff"', "U+D800"),
        (r'"\N{SNOWMN}"', "SNOWMAN"),
        (r'"\400"', "377"),
        (r'"\q"', "raw literal"),
        (r'b"\u0041"', "raw literal"),
        (r'b"\U00000041"', "raw literal"),
        (r'b"\N{SNOWMAN}"', "raw literal"),
        ('b"é"', "ASCII"),
        ('rb"é"', "ASCII"),
        ('f"{1!a}"', "not supported yet"),
        ('rt"{1!s}"', "just `{value}`"),
        ("1 + \\\n2", "parentheses"),
    ],
)
def test_bad_literals(tmp_path: Path, value: str, reason: str):
    """Reject ambiguous numbers, invalid character escapes and unsupported conversions."""
    (tmp_path / "main.crn").write_text(f"def main():\n    print({value})\n", encoding="utf-8")
    result = subprocess.run(
        [sys.executable, "-m", "carnelian", "check", "main.crn"],
        cwd=tmp_path,
        capture_output=True,
        encoding="utf-8",
    )
    assert result.returncode == 1 and reason in result.stderr, result.stderr
