"""Small and arbitrary precision integer powers with a modulus."""

from pathlib import Path

import pytest
from test_run import run


def test_three_integers(tmp_path: Path):
    """The sign follows the last argument, even when the exponent is negative."""
    least = -(2**63)
    cases = [(-2, 3, 5), (2, 3, -5), (2, -1, 5), (2, -1, -5), (0, 0, 3), (0, -1, -1)]
    cases += [(2, 63, least), (least, 9, 11), (3, least, least), (least, 0, -1)]
    program = f"""def main():
    for a, b, m in {cases}:
        print(pow(a, b, mod=m), pow(bigint(a), b, m))
    print(pow(7, bigint(2) ** 70, 19))
"""
    expected = [f"{pow(*args)} {pow(*args)}" for args in cases]
    expected.append(str(pow(7, 2**70, 19)))
    code, out, err = run(tmp_path, program)
    assert code == 0, err
    assert out.splitlines() == expected


@pytest.mark.parametrize("args", ["2, -1, 4", "0, 0, 0", "bigint(2), -1, 4"])
def test_impossible_power_stops(tmp_path: Path, args: str):
    """An undefined result is not silently converted to zero."""
    code, out, err = run(tmp_path, f"def main():\n    print(pow({args}))\n")
    assert code != 0 and not out and "modulus" in err
