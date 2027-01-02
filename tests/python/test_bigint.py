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


@pytest.mark.parametrize("ty,flags", [("bigint", ()), ("int", ("--int", "bigint"))])
def test_literal_patterns_compare_values(tmp_path: Path, ty: str, flags: tuple[str, ...]):
    """A literal compares the actual input and never covers an unrelated integer."""
    text = f"""def named(n: {ty}) -> str:
    match n:
        case 0:
            return "zero"
        case 1 if False:
            return "guard"
        case 1 | -1 as x:
            return str(x)
        case 0x10000000000000000:
            return "huge"
        case -18446744073709551616:
            return "negative"
        case _:
            return "other"


def main():
    print(named(0), named(1), named(-1), named(7))
    print(named(18446744073709551616), named(-18446744073709551616))
"""
    code, out, error = run(tmp_path, text, "", *flags)
    assert code == 0 and out == "zero 1 -1 other\nhuge negative\n", error
    assert error == ("main.crn: int=bigint, float=f64 (command line)\n" if flags else "")
    partial = text.split("        case 1 if")[0] + "\n\ndef main():\n    print(named(7))\n"
    code, out, error = run(tmp_path, partial, "", *flags)
    assert code == 1 and not out and "there is no case for any other value" in error, error


@pytest.mark.parametrize(
    "first,second",
    [
        ("1", "1"),
        ("0", "-0"),
        ("-1", "-0b1"),
        ("1 | 2", "0o2"),
        ("0x10000000000000000", "18446744073709551616"),
        ("-18446744073709551616", "-0x10000000000000000"),
    ],
)
def test_identical_integer_values_are_redundant(tmp_path: Path, first: str, second: str):
    """A change of radix or spelling does not make a new alternative."""
    text = f"""def main():
    match bigint(1):
        case {first}:
            pass
        case {second}:
            pass
        case _:
            pass
"""
    code, _, error = run(tmp_path, text)
    assert code == 1 and ":5:14: type: the cases above take everything" in error, error
    assert error.count("the cases above take everything") == 1, error


@pytest.mark.parametrize("width", ["f32", "f64"])
def test_literal_uses_the_precision_of_equality(tmp_path: Path, width: str):
    """The literal in either comparison uses the subject's width, not the project default."""
    text = """def probe(n: f32) -> bool:
    match n:
        case 0.1:
            return True
        case _:
            return False


def main():
    n: f32 = 0.1
    print(n == 0.1, probe(n))
"""
    code, out, error = run(tmp_path, text, "", "--float", width)
    assert code == 0 and out == "True True\n", error


def test_nested_integer_patterns(tmp_path: Path):
    """A discriminating literal in a field, tuple or list still needs its own comparison."""
    text = """enum Count:
    Known(value: bigint)
    Other


def choose(count: Count, pair: tuple[bigint, bool], items: list[bigint]) -> str:
    match count:
        case Count.Known(0):
            return "zero"
        case _:
            pass
    match pair:
        case (1, True):
            return "one"
        case _:
            pass
    match items:
        case [2]:
            return "two"
        case _:
            return "rest"


def main():
    print(choose(Count.Known(3), (3, True), [2]))
    print(choose(Count.Known(3), (3, True), [3]))
"""
    assert run(tmp_path, text) == (0, "two\nrest\n", "")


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
export twice, copies, Count, optional, shifted, items, square to python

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

def shifted(pair: tuple[bigint, bigint]) -> tuple[bigint, bigint]:
    return pair[1] + 1, pair[0] - 1

def items(values: dict[bigint, bigint]) -> list[bigint]:
    return [k + v for k, v in values.items()]

def square(n: bigint = 41) -> bigint:
    return n * n
""",
    )
    code = """from large import Count, copies, items, optional, shifted, square, twice

values = [0, 1, -1, 127, 128, -128, -129, -(2**64), 2**200, -(2**200), 2**20000, -(2**20000)]
for end in (-2**63, 2**63 - 1, 2**64 - 1):
    values.extend((end - 1, end, end + 1))
assert square() == 1681
for n in values:
    assert type(twice(n)) is int and twice(n) == n * 2
    assert optional(n) == n
    assert shifted((n, -n)) == (1 - n, n - 1)
    assert square(n) == n * n and Count(n).value == n
assert items({x: x + 1 for x in values}) == [2 * x + 1 for x in values]
assert optional(None) is None
assert copies(values) == {n: n + 1 for n in values}
c = Count(2**200)
c.add(-2**100)
assert c.value == 2**200 - 2**100
c.value = -2**1000
assert c.value == -2**1000
class Child(int):
    def __index__(self):
        raise AssertionError("custom index")
    def bit_length(self):
        raise AssertionError("custom bit length")
    def to_bytes(self, *args, **kwargs):
        raise AssertionError("custom to_bytes")

class IndexOnly:
    def __index__(self):
        raise AssertionError("not an integer")

for x in (True, False, Child(-7), Child(2**200)):
    assert type(twice(x)) is int and twice(x) == x * 2
for x in (1.5, None, IndexOnly()):
    try:
        twice(x)
    except TypeError as exc:
        assert "bit_length" in str(exc) and type(x).__name__ in str(exc), exc
    else:
        raise AssertionError("non-integer accepted")
print("rejected")
"""
    assert said(fixed_folder, code)[0] == "rejected"

    command = [sys.executable, "-m", "carnelian", "stubs", "large.crn"]
    stub = subprocess.check_output(command, cwd=fixed_folder, text=True)
    assert "bigint" not in stub and "def twice(n: int) -> int:" in stub
    assert "def optional(n: int | None) -> int | None:" in stub
