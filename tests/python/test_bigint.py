"""Arbitrary-size integer arithmetic and its checked boundaries."""

import subprocess
import sys
from pathlib import Path

import pytest
from test_importing import said, write
from test_run import run

PROGRAM = r"""
from .numbers import twice

LIMIT: bigint = 123456789012345678901234567890


def shown[T: Shown](n: T) -> str:
    return str(n)


def same(a: int | bigint, b: int | bigint) -> bool:
    labels: dict[int | bigint, str] = {a: "x"}
    return a == b and labels[b] == "x"


def given(n: bigint | None) -> bigint:
    return n or bigint(5)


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
    print(given(None), given(bigint(0)), given(n))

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


def test_integer_hash_keeps_unsigned_bits(tmp_path: Path):
    """The same integer hashes alike in a machine word, a distinct type and a bigint."""
    code, out, why = run(
        tmp_path,
        """type EventNo = distinct u64


def high() -> u64:
    rust:
        u64::MAX


def index() -> usize:
    rust:
        usize::MAX


def wide(value: u64) -> EventNo:
    rust:
        EventNo(value)


def main():
    for n in [0, 1, 2305843009213693951, 9223372036854775807]:
        print(hash(n), hash(bigint(n)), hash(EventNo(n)))
    print(hash(high()), hash(wide(high())), hash(bigint(18446744073709551615)))
    print(hash(index()))
    print(hash((high(), 1)) == hash((wide(high()), 1)))
    print(hash(-1), hash(bigint(-1)))
""",
    )
    assert code == 0, why
    expected = [" ".join([str(hash(n))] * 3) for n in (0, 1, 2**61 - 1, 2**63 - 1)]
    expected.append(" ".join([str(hash(2**64 - 1))] * 3))
    expected.extend([str(hash(2 * sys.maxsize + 1)), "True", f"{hash(-1)} {hash(-1)}"])
    assert out.splitlines() == expected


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
        (5, 5, n),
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
        ("len([1]) // 0", "division by zero"),
        ("len([1]) % 0", "division by zero"),
        ('7 // len("")', "division by zero"),
        ('7 % len("")', "division by zero"),
        ("(-9223372036854775807 - 1) // -1", "does not fit into int"),
        ("(-9223372036854775807 - 1) // -len([1])", "does not fit into int"),
        ("bigint(2) << -1", "shift cannot be negative"),
        ("1 << 63", "does not fit into int"),
        ("-1 << 64", "does not fit into int"),
        ("-2 << 63", "does not fit into int"),
        ("0 << -1", "a negative number of steps"),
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


def test_bigint_in_python(fixed_folder: Path):
    """Checks signed integer boundaries, collections and a class through the Python extension."""
    write(
        fixed_folder,
        large="""
export twice, copies, Count, optional to python

class Count:
    value: bigint

    def add(mutable self, n: bigint):
        self.value += n

def twice(n: bigint) -> bigint:
    return n + n

def copies(items: list[bigint]) -> dict[bigint, bigint]:
    return {x: x + 1 for x in items}

def optional(n: bigint | None) -> bigint | None:
    return n
""",
    )
    code = """from large import Count, copies, optional, twice

values = [0, 1, -1, 127, 128, -128, -129, 2**63, -(2**64), 2**20000, -(2**20000)]
for n in values:
    assert type(twice(n)) is int and twice(n) == n * 2
    assert optional(n) == n
assert optional(None) is None
assert copies(values) == {n: n + 1 for n in values}
c = Count(2**200)
c.add(-2**100)
assert c.value == 2**200 - 2**100
c.value = -2**1000
assert c.value == -2**1000
try:
    twice(1.5)
except TypeError:
    print("rejected")
"""
    assert said(fixed_folder, code)[0] == "rejected"

    command = [sys.executable, "-m", "carnelian", "stubs", "large.crn"]
    stub = subprocess.check_output(command, cwd=fixed_folder, text=True)
    assert "bigint" not in stub and "def twice(n: int) -> int:" in stub
    assert "def optional(n: int | None) -> int | None:" in stub
