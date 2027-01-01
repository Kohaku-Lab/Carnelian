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
