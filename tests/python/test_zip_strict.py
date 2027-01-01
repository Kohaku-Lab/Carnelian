"""A strict zip checks for unmatched items when the caller asks for another row."""

from pathlib import Path

import pytest
from test_run import run


def test_a_strict_walk_only_checks_the_rows_it_reads(tmp_path: Path):
    """An explicit flag is evaluated once, including in the outer source of a generator."""
    program = """def flag() -> bool:
    print("flag")
    return True


def main():
    print(list(zip([1, 2], [3, 4], strict=True)))
    print(list(zip([1], [3, 4], strict=False)))
    for i, j in zip(range(2), range(3), strict=flag()):
        print(i, j)
        break
    g = (x + y for x, y in zip([1], [2], strict=flag()))
    print("made")
    print(list(g))
"""
    expected = "[(1, 3), (2, 4)]\n[(1, 3)]\nflag\n0 0\nflag\nmade\n[3]\n"
    assert run(tmp_path, program) == (0, expected, "")


@pytest.mark.parametrize(
    ("sizes", "at", "why", "seen"),
    [
        ((1, 3, 2), 2, "longer", "1 0\n2 0\n3 0\n2 1\n"),
        ((1, 1, 2), 3, "longer", "1 0\n2 0\n3 0\n3 1\n"),
        ((3, 1, 3), 2, "shorter", "1 0\n2 0\n3 0\n1 1\n"),
    ],
)
def test_mismatch_consumes_only_the_first_unpaired_item(tmp_path: Path, sizes, at, why, seen):
    """Each source announces every item it has actually produced."""
    args = ", ".join(f"items({i}, {n})" for i, n in enumerate(sizes, 1))
    program = f"""def items(label: int, n: int) -> yield int:
    for i in range(n):
        print(label, i)
        yield i


def main():
    print(list(zip({args}, strict=True)))
"""
    code, out, err = run(tmp_path, program)
    assert code != 0 and out == seen and f"argument {at} is {why}" in err
