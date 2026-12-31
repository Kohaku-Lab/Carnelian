"""Standard library names and the order in which they read and write values."""

from pathlib import Path

import pytest
from programs import lines, run


def test_counter_uses_the_original_receiver_and_key(folder: Path):
    """An update reads once before the right side. A plain assignment starts on the right."""
    program = """from std.collections import Counter


def which(mutable c: Counter[str]) -> Counter[str]:
    print("receiver")
    return c


def key() -> str:
    print("key")
    return "a"


def change(mutable c: Counter[str]) -> int:
    print("rhs")
    c["a"] = 100
    return 3


def replace(mutable cs: list[Counter[str]]) -> int:
    cs[0] = Counter(["a"])
    return 5


def main():
    c = Counter[str]()
    c["a"] = 4
    which(c)[key()] += change(c)
    print(c["a"])
    which(c)[key()] = change(c)
    print(c["a"])
    cs = [c]
    cs[0]["a"] += replace(cs)
    print(c["a"], cs[0]["a"])
"""
    assert lines(folder, program) == [
        "receiver",
        "key",
        "rhs",
        "7",
        "rhs",
        "receiver",
        "key",
        "3",
        "8 1",
    ]


def test_update_adds_counts_but_counts_pairs_as_keys(folder: Path):
    """A zero count stays present. Ties keep their first-seen order."""
    program = """from std.collections import Counter as Count


def main():
    c = Count(["a", "a", "b"])
    c["b"] = 0
    c.update({"a": -2, "c": 0, "d": -1})
    other = c
    c.update(other)
    c.update(Count[str](["a"]))
    remove = {"a": -1}
    c.update(remove if len(c) else {"ignored": 1})
    c.update([])
    c.update({})
    print(c["x"], len(c), c.most_common(n=None))
    print(c.most_common(-1), c.most_common(0))
    pairs = Count[tuple[str, int]]()
    pairs.update([("a", 2), ("a", 2)])
    print(pairs[("a", 2)])
"""
    assert lines(folder, program) == ["0 4 [('a', 0), ('b', 0), ('c', 0), ('d', -2)]", "[] []", "2"]


def test_item_update_preserves_shared_collections(folder: Path):
    """A class setter sees the same list that its getter gave the caller."""
    program = """class Box:
    items: list[int]

    def __getitem__(self, at: int) -> list[int]:
        return self.items

    def __setitem__(mutable self, at: int, value: list[int]):
        self.items = value


def main():
    box = Box([1])
    alias = box[0]
    box[0] += [2]
    print(alias, box[0])
"""
    assert lines(folder, program) == ["[1, 2] [1, 2]"]


def test_deque_keeps_the_items_not_the_list(folder: Path):
    """Rebalancing the ends preserves object identity."""
    program = """from std.collections import Deque


class Point:
    x: int


def main():
    p = Point(1)
    xs = [p, p, p, p]
    d = Deque(xs)
    xs[0] = Point(10)
    first = d.popleft()
    first.x = 5
    print(p.x, d[-len(d)].x, d[-1].x, xs[0].x)
"""
    assert lines(folder, program) == ["5 5 5 10"]


def test_prefix_iterators_stop_testing_at_the_boundary(folder: Path):
    """A prefix advances a shared cursor only on demand, not when created or closed."""
    program = """from std.itertools import takewhile as take, dropwhile
from std.seq import reduce


def even(n: int) -> bool:
    print(n)
    return n % 2 == 0


def make(xs: list[int]) -> Iterator[int]:
    limit = 9
    return take(lambda n: n < limit, xs)


def main():
    xs = [2, 4, 3, 8]
    g = (x for x in xs)
    prefix = take(even, g)
    print("ready")
    print(list(prefix))
    print(next(g))
    h = (x for x in xs)
    print(list(dropwhile(even, h)))
    k = (x for x in xs)
    short = take(even, k)
    print(next(short))
    short.close()
    print(next(k))
    saved = make(xs)
    xs[1] = 6
    xs.append(1)
    print(list(saved))
    print(reduce(lambda s, n: s + str(n), (x for x in xs), "="))
"""
    assert lines(folder, program) == [
        "ready",
        "2",
        "4",
        "3",
        "[2, 4]",
        "8",
        "2",
        "4",
        "3",
        "[3, 8]",
        "2",
        "2",
        "4",
        "[2, 6, 3, 8, 1]",
        "=26381",
    ]


@pytest.mark.parametrize(
    ("expression", "message"),
    [
        ("Deque[int]().pop()", "empty deque"),
        ("Deque[int]().popleft()", "empty deque"),
        ("Deque([1])[-2]", "deque index out of range"),
        ("Deque([1])[1]", "deque index out of range"),
        ('with_suffix("a", ".x/y")', "separators"),
        ('with_suffix("a", "zip")', "starts with a dot"),
    ],
)
def test_invalid_operations_stop(folder: Path, expression: str, message: str):
    """An invalid operation never substitutes a missing item or a different path."""
    file = folder / "invalid.crn"
    file.write_text(
        "from std.collections import Deque\nfrom std.path import with_suffix\n\n"
        f"def main():\n    print({expression})\n"
    )
    code, _, why = run(file)
    assert code != 0 and message in why, why


@pytest.mark.parametrize(
    ("source", "message"),
    [
        ("from std.text import pad_left", "rjust"),
        ("from std.fs import mkdir_all", "create_dir_all"),
        ("from std.path import extension", "suffix"),
        ("from std.regex import find_all", "find_iter"),
        ("from std.seq import fold", "reduce(step, items, initial)"),
        ("from std.math import nan as bad\n\ndef main():\n    print(bad())", "constant"),
        ("from std.collections import Deque\n\ndef main():\n    Deque([2]).front()", "[0]"),
        ("from std.collections import Counter\n\ndef main():\n    Counter([1]).add(1)", "+="),
        (
            "from std.collections import Counter\n\ndef f(c: Counter[int]):\n    c[1] += 2",
            "mutable",
        ),
        ("from std.collections import Counter\n\ndef f(c: Counter[int]):\n    c[1] = 2", "mutable"),
    ],
)
def test_wrong_names_and_read_only_receivers(folder: Path, source: str, message: str):
    """The checker explains the new spelling or the required permission."""
    file = folder / "wrong.crn"
    file.write_text(source + "\n")
    code, _, why = run(file)
    assert code != 0 and message in why and "rust:" not in why, why
