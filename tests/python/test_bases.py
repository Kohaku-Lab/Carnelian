"""Integer bases on both sides of the text boundary."""

from pathlib import Path

from test_run import run


def test_integer_representations(tmp_path: Path):
    """The minus sign stands before the base, including for the smallest int."""
    values = [0, 1, -42, -(2**63), 2**63 - 1]
    big = 2**123 + 7
    program = f"""def main():
    for n in {values}:
        print(hex(n), bin(n), oct(n))
    big = bigint(2) ** 123 + 7
    for k in [big, -big]:
        print(hex(k), bin(k), oct(k))
"""
    expected = [f"{hex(n)} {bin(n)} {oct(n)}" for n in [*values, big, -big]]
    code, out, err = run(tmp_path, program)
    assert code == 0, err
    assert out.splitlines() == expected


def test_unsupported_base_input_is_a_source_error(tmp_path: Path):
    """A floating point input would require a rounding choice."""
    code, out, err = run(tmp_path, "def main():\n    print(hex(1.5))\n")
    assert code == 1 and not out and "takes an integer" in err


def test_read_an_integer_in_a_given_base(tmp_path: Path):
    """Read signs, prefixes, spaces and separators according to the requested base."""
    cases = [
        ("-0x_Ff", 16),
        ("0X11", 0),
        ("0_0", 0),
        ("-8000000000000000", 16),
        ("8000000000000000", 16),
        ("010", 0),
        ("  +10_1 ", 2),
        ("-0o17", 0),
        ("0B100", 0),
        ("ff", 16),
        ("zZ", 36),
        ("", 16),
        ("F", 1),
        ("F", 37),
        ("12__3", 10),
        ("0x", 16),
        ("_12", 10),
        ("12_", 10),
        ("0b1", 16),
    ]
    expected = []
    for text, base in cases:
        try:
            number = int(text, base)
        except ValueError:
            expected.append("invalid")
        else:
            expected.append(str(number) if -(2**63) <= number < 2**63 else "invalid")
    cases.append(("１２", 10))
    expected.append("invalid")
    program = f"""def main():
    for text, base in {cases}:
        try:
            print(int(text, base=base))
        except ParseError:
            print("invalid")
    print(int("1001", 2) or stop)
"""
    code, out, err = run(tmp_path, program)
    assert code == 0, err
    assert out.splitlines() == [*expected, "9"]


def test_a_base_describes_text(tmp_path: Path):
    """The two-argument conversion never reinterprets a numeric value."""
    code, out, err = run(tmp_path, "def main():\n    print(int(12, 16))\n")
    assert code == 1 and not out and "with a base reads text" in err
