"""Compare finite observations of the iterator tools with Python's itertools."""

import itertools as it
from pathlib import Path

import pytest
from programs import lines, run


def test_finite_results(folder: Path):
    """Each line compares a complete iterator or a bounded prefix, including tuple shape."""
    program = """from std.itertools import (
    accumulate, chain, count, cycle, dropwhile, filterfalse, islice, pairwise, product,
    repeat, starmap, takewhile, zip_longest,
)


def main():
    xs = [1, 2, 2, 3, 1]
    print(list(islice(count(8, -3), 4)))
    print(list(islice(count(7, 0), 3)))
    print(list(islice(cycle(xs), 8)))
    print(list(repeat("tea", 3)))
    print(list(repeat(1, -1)))
    print(list(islice(repeat(0), 3)))
    print(list(chain(xs, [4], [5])))
    print(list(chain(xs, (x for x in xs))))
    print(list(accumulate(xs)))
    print(list(accumulate(xs, lambda a, b: a * b, initial=7)))
    print(list(accumulate([], initial=0)))
    print(list(accumulate(xs, lambda a, b: a * b, initial=None)))
    print(list(pairwise(xs)))
    print(list(islice(xs, 1, None, 2)))
    print(list(takewhile(lambda n: n < 3, xs)))
    print(list(dropwhile(lambda n: n < 3, xs)))
    print(list(filterfalse(lambda n: n < 3, xs)))
    print(list(starmap(lambda x, y: x + y, [(2, 3), (4, 5)])))
    print(list(zip_longest(xs, ["a", "b"])))
    print(list(zip_longest(xs, [7], fillvalue=9)))
    print(list(product(xs, ["a", "b"])))
"""
    xs = [1, 2, 2, 3, 1]
    expected = [
        it.islice(it.count(8, -3), 4),
        it.islice(it.count(7, 0), 3),
        it.islice(it.cycle(xs), 8),
        it.repeat("tea", 3),
        it.repeat(1, -1),
        it.islice(it.repeat(0), 3),
        it.chain(xs, [4], [5]),
        it.chain(xs, iter(xs)),
        it.accumulate(xs),
        it.accumulate(xs, lambda a, b: a * b, initial=7),
        it.accumulate([], initial=0),
        it.accumulate(xs, lambda a, b: a * b, initial=None),
        it.pairwise(xs),
        it.islice(xs, 1, None, 2),
        it.takewhile(lambda n: n < 3, xs),
        it.dropwhile(lambda n: n < 3, xs),
        it.filterfalse(lambda n: n < 3, xs),
        it.starmap(lambda x, y: x + y, [(2, 3), (4, 5)]),
        it.zip_longest(xs, ["a", "b"]),
        it.zip_longest(xs, [7], fillvalue=9),
        it.product(xs, ["a", "b"]),
    ]
    assert lines(folder, program) == [str(list(items)) for items in expected]


def test_source_order_and_mutable_group_keys(folder: Path):
    """Build arguments in source order. A retained key can change between reads."""
    program = """from std.itertools import groupby, product


def made(n: int) -> list[int]:
    print("made", n)
    return [n]


def main():
    print(list(product(second=made(2), first=made(1))))
    xs = [[1], [2]]
    groups = groupby(xs)
    print(list(next(groups)[1]))
    xs[1][0] = 1
    print([k for k, g in groups])
"""
    xs = [[1], [2]]
    groups = it.groupby(xs)
    first = str(list(next(groups)[1]))
    xs[1][0] = 1
    rest = str([k for k, g in groups])
    assert lines(folder, program) == ["made 2", "made 1", "[(1, 2)]", first, rest]


def test_group_progress(folder: Path):
    """Old groups cannot read a later run, even when the same key occurs again."""
    program = """from std.itertools import groupby, repeat, islice


def key(x: str) -> str:
    print("key", x)
    return x


def main():
    groups = groupby(["a", "a", "b", "b", "a"], key)
    k1, a = next(groups)
    print(k1)
    print(list(a))
    k2, b = next(groups)
    print(k2, next(b))
    k3, c = next(groups)
    print(k3, list(b), list(c))
    print(list(next(groupby(["a", "a", "b"]))[1]))
    k4, d = next(groupby(repeat(7)))
    print(k4, list(islice(d, 3)))
"""
    expected = []

    def key(x):
        """Trace exactly which items have been consumed."""
        expected.append(f"key {x}")
        return x

    groups = it.groupby("aabba", key)
    k1, a = next(groups)
    expected.append(k1)
    expected.append(str(list(a)))
    k2, b = next(groups)
    expected.append(f"{k2} {next(b)}")
    k3, c = next(groups)
    expected.append(f"{k3} {list(b)} {list(c)}")
    expected.append(str(list(next(it.groupby("aab"))[1])))
    k4, d = next(it.groupby(it.repeat(7)))
    expected.append(f"{k4} {list(it.islice(d, 3))}")
    assert lines(folder, program) == expected


def test_slice_consumption(folder: Path):
    """Asking a slice to finish can consume more than taking its last result."""
    program = """from std.itertools import count, islice


def main():
    for n in range(4):
        s = count()
        part = islice(s, 2, 7, 3)
        for i in range(n):
            _ = next(part, -1)
        print(next(s))
    for start, end in [(5, 2), (5, 5), (0, 0)]:
        other = count()
        print(list(islice(other, start, end)), next(other))
"""
    expected = []
    for n in range(4):
        source = it.count()
        part = it.islice(source, 2, 7, 3)
        for _ in range(n):
            next(part, -1)
        expected.append(str(next(source)))
    for start, end in [(5, 2), (5, 5), (0, 0)]:
        other = it.count()
        expected.append(f"{list(it.islice(other, start, end))} {next(other)}")
    assert lines(folder, program) == expected


def test_optional_items(folder: Path):
    """None in the input is not exhaustion."""
    program = """from std.itertools import pairwise, zip_longest, groupby, accumulate


def main():
    xs: list[int | None] = [None, 1, None]
    shared = (x for x in xs)
    print(list(zip_longest(shared, shared, fillvalue=9)))
    print(list(pairwise(xs)))
    for key, members in groupby(xs):
        print(key, list(members))
    print(list(accumulate(xs, lambda a, b: b)))
"""
    xs = [None, 1, None]
    shared = iter(xs)
    expected = [str(list(it.zip_longest(shared, shared, fillvalue=9))), str(list(it.pairwise(xs)))]
    expected.extend(f"{k} {list(g)}" for k, g in it.groupby(xs))
    expected.append(str(list(it.accumulate(xs, lambda a, b: b))))
    assert lines(folder, program) == expected


@pytest.mark.parametrize(
    ("source", "message"),
    [
        ("from std.seq import takewhile", "from std.itertools import takewhile"),
        ("from std.seq import dropwhile", "from std.itertools import dropwhile"),
        ("from std.itertools import batched", "batched"),
        ("from std.itertools import combinations", "combinations"),
        ("from std.itertools import permutations", "permutations"),
        ("from std.itertools import _walk", "_walk"),
        (
            "from std.itertools import repeat\n\ndef main():\n"
            "    g = repeat[Iterator[int]]([1, 2], 2)",
            "Iterator",
        ),
        (
            "from std.itertools import cycle\n\ndef f(g: Iterator[int]) -> Iterator[int]:\n"
            "    return cycle(g)",
            "mutable",
        ),
        (
            "from std.itertools import zip_longest\n\ndef main():\n"
            "    xs: list[int | None] = [None, 2]\n    print(list(zip_longest(xs, xs)))",
            "fillvalue",
        ),
    ],
)
def test_unavailable_signatures_are_rejected(folder: Path, source: str, message: str):
    """A wrong signature must fail at checking, not at Rust compilation."""
    path = folder / "wrong.crn"
    path.write_text(source + "\n")
    code, _, why = run(path)
    assert code != 0 and message in why and "rust:" not in why, why


@pytest.mark.parametrize("bounds", [(-1,), (2, -1), (0, 1, 0), (0, 2, -1)])
def test_bad_slice_stops_before_first_read(folder: Path, bounds: tuple[int, ...]):
    """Negative bounds and nonpositive steps fail before the first item is requested."""
    with pytest.raises(ValueError):
        it.islice(it.count(), *bounds)
    path = folder / "invalid.crn"
    path.write_text(
        "from std.itertools import count, islice\n\ndef main():\n"
        f"    g = islice(count(), {', '.join(map(str, bounds))})\n"
        '    print("created")\n'
    )
    code, output, why = run(path)
    assert code != 0 and not output and "islice" in why and "rust:" not in why, why
