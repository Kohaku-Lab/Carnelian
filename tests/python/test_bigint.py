"""Arbitrary-size integer arithmetic and its checked boundaries."""

from pathlib import Path

import pytest
from test_run import run

PROGRAM = r"""
from .numbers import twice

LIMIT: bigint = 123456789012345678901234567890


def shown[T: Shown](n: T) -> str:
    return str(n)


def same(a: int | bigint, b: int | bigint) -> bool:
    labels: dict[int | bigint, str] = {a: "x"}
    return a == b and labels[b] == "x"


def main():
    n = bigint(2) ** 200
    print(n, n + 1, 1 - n, twice(7), twice(n), LIMIT)
    print(n & 3, n | 3, n ^ 3, n >> 197, -n << 2)
    print(abs(-n), n * n, pow(n, 2), hash(n), bool(n), bool(bigint(0)))
    print(-n // 3, n % -3, divmod(-n, 3))
    print(sorted([1, n, -n]), sum([n, 1]), min(n, 1), max([n, 1]))
    print(shown(n), f"{n:,}", same(2, bigint(2)))
    print(bigint(-1.5), int(bigint(7)), bigint(0x10000000000000000))
    print(bigint("  -12_345  ") or stop)

    huge = n ** 10
    print(huge / huge, huge / (huge * -3), huge / 1 if False else 0.0)
    precise = bigint(9007199254740993)
    rounded = 9007199254740992.0
    print(precise + 0.5, 0.5 + precise, precise == rounded, rounded < precise)
    assert precise > rounded and rounded < precise
    assert rounded != precise

    try:
        bigint("1__2")
    except ParseError:
        print("bad text")
"""


def test_bigint_matches_unbounded_integers(tmp_path: Path):
    """Checks both operand orders, mixed numbers, collections, parsing and cross-file calls."""
    (tmp_path / "numbers.crn").write_text("def twice(n: bigint) -> bigint:\n    return n + n\n")
    code, out, why = run(tmp_path, PROGRAM)
    assert code == 0, why
    n = 2**200
    huge = n**10
    precise = 9007199254740993
    rounded = 9007199254740992.0
    expected = [
        (n, n + 1, 1 - n, 14, n * 2, 123456789012345678901234567890),
        (n & 3, n | 3, n ^ 3, n >> 197, -n << 2),
        (abs(-n), n * n, pow(n, 2), hash(n), True, False),
        (-n // 3, n % -3, divmod(-n, 3)),
        (sorted([1, n, -n]), n + 1, 1, n),
        (str(n), f"{n:,}", True),
        (-1, 7, 2**64),
        (-12345,),
        (huge / huge, huge / (huge * -3), 0.0),
        (precise + 0.5, 0.5 + precise, precise == rounded, rounded < precise),
        ("bad text",),
    ]
    assert out.splitlines() == [" ".join(map(str, row)) for row in expected]


@pytest.mark.parametrize(
    ("expression", "message"),
    [
        ("bigint(2 ** 200)", "bigint(a) ** b"),
        ("9223372036854775807 * 2", "bigint(a) * b"),
        ("int(bigint(2) ** 200)", "does not fit into int"),
        ("float(bigint(2) ** 2000)", "does not fit into float"),
        ("bigint(2) ** 2000 / 1", "does not fit into float"),
        ("bigint(2) ** -1", "negative power"),
        ("bigint(2) // 0", "division by zero"),
        ("bigint(2) << -1", "shift cannot be negative"),
    ],
)
def test_checked_integer_boundaries(tmp_path: Path, expression: str, message: str):
    """Checks runtime stops at the line that performs the operation."""
    code, _, why = run(tmp_path, f"def main():\n    print({expression})\n")
    assert code != 0 and "main.crn:2:" in why and message in why, why


@pytest.mark.parametrize(
    ("statement", "repair"),
    [
        ("n: int = bigint(1)", "int(...)"),
        ("n = 123456789012345678901", "bigint(123456789012345678901)"),
        ("n = bigint(2) << bigint(1)", "int(...)"),
        ('n = bigint("1")', "ParseError"),
    ],
)
def test_bigint_repairs(tmp_path: Path, statement: str, repair: str):
    """Rejects implicit narrowing, oversized ints and unchecked text."""
    code, _, why = run(tmp_path, f"def main():\n    {statement}\n")
    assert code == 1 and repair in why, why
