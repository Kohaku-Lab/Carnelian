"""Stored generator expressions, the values they see, and their consumers."""

from pathlib import Path

import pytest
from test_run import run


def test_source_now_filters_and_nested_loops_later(tmp_path: Path):
    """Each outer item gets its own inner source after the first request."""
    program = """def read(n: int) -> list[int]:
    print("read", n)
    return [n, n + 1]


def main():
    g = (x + y for x in read(1) for y in read(x) if x != y)
    print("ready")
    print(next(g))
    print(list(g), list(g))
"""
    assert run(tmp_path, program) == (0, "read 1\nready\nread 1\n3\nread 2\n[5] []\n", "")


def test_shared_progress_and_live_collection(tmp_path: Path):
    """A new name for the collection does not move the cursor to that collection."""
    program = """def total(mutable g: Iterator[int]) -> int:
    return sum(g)


def main():
    xs = [1, 2]
    g = (x * 2 for x in xs)
    alias = g
    xs.append(3)
    xs = [9]
    print(next(alias), 4 in g, total(alias), list(g), xs)
    print(total(x for x in range(4)))
"""
    assert run(tmp_path, program) == (0, "2 True 6 [] [9]\n6\n", "")


def test_reverse_cursor_has_its_start_but_not_a_snapshot(tmp_path: Path):
    """The last index is fixed when reversed is called, while the items stay live."""
    program = """def main():
    xs = [1, 2]
    g = (x for x in reversed(xs))
    xs.append(3)
    xs[0] = 4
    print(list(g))
"""
    assert run(tmp_path, program) == (0, "[2, 4]\n", "")


def test_each_iteration_captures_its_own_divisor(tmp_path: Path):
    """Each filter reads from the previous progress value, not from itself."""
    program = """def main():
    g = (x for x in range(2, 23))
    primes: list[int] = []
    while len(primes) < 8:
        p = next(g)
        primes.append(p)
        g = (x for x in g if x % p != 0)
    print(primes)
"""
    assert run(tmp_path, program) == (0, "[2, 3, 5, 7, 11, 13, 17, 19]\n", "")


def test_ordinary_function_retains_the_handle_not_an_item(tmp_path: Path):
    """An owned item used only to read its field is free before the next request."""
    program = """class P:
    hp: int


def scores(team: list[own P]) -> Iterator[int]:
    return (p.hp for p in team)


def main():
    team: list[own P] = [P(1), P(2), P(3)]
    g = scores(team)
    print(next(g))
    team.pop(0)
    print(list(g))
"""
    assert run(tmp_path, program) == (0, "1\n[3]\n", "")


def test_fallible_items_and_partial_updates(tmp_path: Path):
    """Constructing the expression cannot raise an item error, and extend is incremental."""
    program = """def parse(rows: list[str]) -> (Iterator[int] raise ParseError):
    return (int(s) for s in rows)


def main():
    xs = [0]
    g = parse(["1", "2", "bad"])
    print("ready")
    try:
        xs.extend(g)
    except ParseError:
        print(xs)
    print(next(g, None) or stop)
"""
    assert run(tmp_path, program) == (0, "ready\n[0, 1, 2]\nNone\n", "")


def test_close_before_first_poll_releases_a_started_source(tmp_path: Path):
    """An active close reports the source error even before this expression gives an item."""
    program = """class Close(Exception):
    n: int


def fail() raise Close:
    raise Close(4)


def rows() -> yield int raise Close:
    try:
        yield 1
        yield 2
    finally:
        fail() or raise


def started() -> (Iterator[int] raise Close) raise Close:
    g = rows()
    print(next(g) or raise)
    return g


class Open(Exception):
    n: int


def other() -> list[int] raise Open:
    raise Open(7)


def main():
    g = (s + 1 for s in (started() or stop))
    print("made")
    try:
        g.close()
    except Close as e:
        print("close", e.n)

    try:
        later = (x + y for x, y in zip(started(), other()))
        print("unexpected")
    except Open:
        print("open")
    except Close as e:
        print("released", e.n)
"""
    assert run(tmp_path, program) == (0, "1\nmade\nclose 4\n1\nreleased 4\n", "")


def test_consumers_take_progress_or_an_expression(tmp_path: Path):
    """Stored and direct expressions feed strings, sets and dictionaries."""
    program = """def main():
    labels = (str(x) for x in range(3))
    print("--".join(labels), list(labels))
    print(",".join(str(x) for x in range(3)))
    keys = {1}
    keys.update(i for i in [2, 3, 1])
    print(sorted(keys))
    d = {"one": 1}
    pairs = ((str(i), i) for i in range(3))
    d.update(pairs)
    d.update((str(i), i + 1) for i in range(3))
    print(d["one"], d["1"])
"""
    assert run(tmp_path, program) == (0, "0--1--2 []\n0,1,2\n[1, 2, 3]\n1 2\n", "")


@pytest.mark.parametrize(
    ("program", "reason"),
    [
        (
            "def main():\n    n = 2\n    g = (x * n for x in [1])\n    n = 3\n    print(list(g))",
            "a stored iterator needs a value that stays the same",
        ),
        (
            'def main():\n    rows = (int(s) for s in ["bad"])\n'
            "    g = (x for x in list(rows))\n    print(list(g))",
            "nothing says what happens then",
        ),
        (
            "def scores(team: view list[int]) -> Iterator[int]:\n    return (x for x in team)",
            "borrow would cross a yield",
        ),
        (
            "class P:\n    n: int\n\ndef items(xs: list[own P]) -> Iterator[P]:\n"
            "    return (p for p in xs)",
            "cannot be elsewhere",
        ),
    ],
)
def test_reject_unstable_or_borrowed_inputs(tmp_path: Path, program: str, reason: str):
    """The compiler diagnoses missed bindings and borrowed storage before Rust runs."""
    code, output, error = run(tmp_path, program + "\n")
    assert code != 0 and output == "" and reason in error
