"""Calling, advancing and closing functions that give one item at a time."""

import subprocess
import sys
from pathlib import Path

import pytest
from test_run import run


def test_explain_names_copies_kept_by_the_producer(tmp_path: Path):
    """Borrowed text and bytes are copied at the call, not shared lists or owned inputs."""
    code = """def lengths(title: str, data: bytes, names: list[str], last: own str) -> yield int:
    yield len(title)
    yield len(data)
    yield len(names)
    yield len(last)
"""
    (tmp_path / "main.crn").write_text(code, encoding="utf-8")
    said = subprocess.check_output(
        [sys.executable, "-m", "carnelian", "explain", "main.crn"], cwd=tmp_path, encoding="utf-8"
    )
    assert "main.crn:1:13: copy: `title` is copied" in said
    assert "main.crn:1:25: copy: `data` is copied" in said
    assert said.endswith("2 values are copied\n")


def test_producer_keeps_handles_after_the_call(tmp_path: Path):
    """Even a class used in an owned field must outlive the call that makes a producer."""
    program = """class Player:
    hp: int


class Team:
    lead: own Player


def scores(p: Player, mutable g: Iterator[int]) -> yield int:
    yield p.hp
    yield next(g)


def values() -> yield int:
    yield 3


def main():
    p = Player(1)
    g = values()
    stream = scores(p, g)
    p.hp += 1
    print(list(stream), next(g, 0))
"""
    assert run(tmp_path, program) == (0, "[2, 3] 0\n", "")


def test_arguments_are_eager_but_the_body_waits(tmp_path: Path):
    """Two calls have independent positions. Another name shares the position."""
    program = """def mark(i: int) -> int:
    print("arg", i)
    return i


def values(first: int, last: int = mark(2)) -> yield int | None:
    print("start", first)
    yield first
    yield None
    yield last


def main():
    g = values(mark(1))
    alias = g
    h = values(3, 4)
    print("made")
    print(next(g, mark(9)))
    print(next(h))
    print(list(alias), list(h), next(g, 0))
    values(7, 8).close()
"""
    expected = "arg 1\narg 2\nmade\narg 9\nstart 1\n1\nstart 3\n3\n[None, 2] [None, 4] 0\n"
    assert run(tmp_path, program) == (0, expected, "")


def test_membership_consumes_through_the_match(tmp_path: Path):
    """Search evaluates both operands once and releases just the handle it took."""
    program = """def needle() -> int:
    print("needle")
    return 2


def values() -> yield int:
    try:
        for i in range(5):
            print("give", i)
            yield i
    finally:
        print("closed")


def source() -> Iterator[int]:
    print("source")
    return values()


def main():
    print(needle() in source())
    g = values()
    h = g
    print(1 not in g, next(h))
    print(0 in h, list(g))
"""
    expected = (
        "needle\nsource\ngive 0\ngive 1\ngive 2\nclosed\nTrue\n"
        "give 0\ngive 1\ngive 2\nFalse 2\ngive 3\ngive 4\nclosed\nFalse []\n"
    )
    assert run(tmp_path, program) == (0, expected, "")


def test_membership_compares_without_rounding_the_needle(tmp_path: Path):
    """The nearest representable float is not equal to this integer."""
    program = """def values() -> yield float:
    yield 9007199254740992.0
    yield 2.0


def main():
    g = values()
    print(9007199254740993 in g, list(g))
    print(9007199254740993 not in values(), 2 in values())
"""
    assert run(tmp_path, program) == (0, "False []\nTrue True\n", "")


def test_walk_releases_the_cell_before_it_asks_for_items(tmp_path: Path):
    """Replacing a cell changes the list, not the walk that already took its handle."""
    program = """def values(i: int) -> yield int:
    try:
        yield i
        yield i + 1
    finally:
        print("closed", i)


def replace(mutable sources: list[Iterator[int]]):
    for i in sources[0]:
        print(i)
        sources[0] = values(8)
    print("after")


def main():
    sources = [values(1)]
    replace(sources)
    print(list(sources[0]))
"""
    expected = "1\n2\nclosed 1\nafter\nclosed 8\n[8, 9]\n"
    assert run(tmp_path, program) == (0, expected, "")


def test_live_source_and_item_identity(tmp_path: Path):
    """A retained item stays the same even when the list is changed during a pause."""
    program = """class Player:
    hp: int


def twice(team: list[Player]) -> yield Player:
    for player in team:
        yield player
        yield player


def main():
    team = [Player(1)]
    g = twice(team)
    member = next(g)
    member.hp += 10
    team[0] = Player(0)
    team.append(Player(2))
    print([p.hp for p in g])
"""
    assert run(tmp_path, program) == (0, "[11, 2, 2]\n", "")


def test_close_at_last_release_or_end_of_with(tmp_path: Path):
    """Walks pin their source and close in reverse order, unless somebody kept a handle."""
    program = """def logged(label: str) -> yield int:
    try:
        yield 1
        yield 2
        print("end", label)
    finally:
        print("close", label)


def main():
    g = logged("A")
    for x, y in zip(g, logged("B")):
        print(x, y)
        break
    with g as it:
        print(next(it))
    g.close()
    print(next(g, 0))
    for i, j in zip(logged("L"), logged("R")):
        print(i, j)
        break
    print(next(logged("T")))
"""
    expected = "1 1\nclose B\n2\nclose A\n0\n1 1\nclose R\nclose L\nclose T\n1\n"
    assert run(tmp_path, program) == (0, expected, "")


def test_across_files_and_bare_raise(tmp_path: Path):
    """An iterator hands over a caught error only once, through a different error set."""
    source = """class Bad(Exception):
    n: int


def items(n: int) -> yield int raise Bad, IoError:
    if n < 0:
        print(read_text("missing") or raise)
    try:
        raise Bad(n)
    except Bad as e:
        yield e.n
        raise
"""
    (tmp_path / "items.crn").write_text(source, encoding="utf-8")
    program = """from .items import Bad, items


def saved() -> (Iterator[int] raise IoError, Bad):
    return items(7)


def main():
    g = saved()
    print(next(g) or stop)
    try:
        print(list(g))
    except Bad as e:
        print("caught", e.n)
    except IoError:
        print("missing")
    print(next(g, None) or stop)
"""
    assert run(tmp_path, program) == (0, "7\ncaught 7\nNone\n", "")


def test_close_failure_replaces_pending_value(tmp_path: Path):
    """An active release reports to the consumer. Passive release only writes to stderr."""
    program = """class Bad(Exception):
    n: int


def fail() raise Bad:
    raise Bad(4)


def items() -> yield int raise Bad:
    try:
        yield 1
    finally:
        fail() or raise


def main():
    try:
        print(next(items()))
    except Bad as e:
        print("caught", e.n)
    try:
        print(1 in items())
    except Bad as e:
        print("search", e.n)
    g = items()
    print(next(g) or stop)
    print("done")
"""
    code, output, error = run(tmp_path, program)
    assert (code, output) == (0, "caught 4\nsearch 4\n1\ndone\n")
    assert "main.crn:" in error
    assert error.count("closing an iterator: Bad(n=4)") == 1


def test_cancel_skips_the_producers_handler(tmp_path: Path):
    """A cancelled producer closes its manager, but does not resume in an except block."""
    program = """class Bad(Exception):
    n: int


class Work:
    n: int

    def __enter__(self) -> Work:
        return self

    def __exit__(mutable self, failed: bool, error: Exception | None) raise Bad:
        print(failed, error is None)
        raise Bad(self.n)


def values() -> yield int raise Bad:
    try:
        with Work(3):
            yield 1
            yield 2
    except Bad:
        print("inside")


def main():
    try:
        for value in values():
            print(value)
            break
    except Bad as e:
        print("outside", e.n)
    print(list(values()) or stop)
"""
    expected = "1\nTrue True\noutside 3\nFalse True\ninside\n[1, 2]\n"
    assert run(tmp_path, program) == (0, expected, "")


def test_close_may_fail_even_if_the_body_catches_the_error(tmp_path: Path):
    """A producer must declare failures on the cancellation path too."""
    program = """class Bad(Exception):
    n: int


def fail() raise Bad:
    raise Bad(1)


def values() -> yield int:
    try:
        try:
            yield 1
        finally:
            fail() or raise
    except Bad:
        pass


def main():
    print(next(values()))
"""
    code, output, error = run(tmp_path, program)
    assert (code, output) == (1, "")
    assert "`Bad` goes to the caller" in error
    assert "raise Bad" in error


@pytest.mark.parametrize(
    ("body", "message"),
    [
        ("return", "the iterator is exhausted"),
        ("yield next(gs[0])", "this iterator is already running"),
    ],
)
def test_invalid_request_stops(tmp_path: Path, body: str, message: str):
    """Neither exhaustion nor reentry is an item error."""
    program = f"""def items(mutable gs: list[Iterator[int]]) -> yield int:
    yield 5
    {body}


def main():
    gs: list[Iterator[int]] = []
    g = items(gs)
    gs.append(g)
    print(next(g))
    print(next(g))
"""
    code, output, error = run(tmp_path, program)
    assert (code, output) == (101, "5\n")
    assert message in error
    if body.startswith("yield"):
        assert "main.crn:3" in error


@pytest.mark.parametrize("plain", ["", "loops", "all"])
def test_walk_can_change_the_object_its_consumer_reads(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, plain: str
):
    """Each resume and the final release can change a field read inside the loop."""
    monkeypatch.setenv("CARNELIAN_PLAIN", plain)
    program = """class Log:
    entries: list[int]


def updates(mutable log: Log, first: int) -> yield int:
    try:
        for i in range(2):
            log.entries = [first + i]
            yield first + i
    finally:
        log.entries = [-first]


def main():
    log = Log([0])
    for i, n in enumerate(updates(log, 1)):
        print(i, n, log.entries[0])
    print(log.entries[0])
    for a, b in zip(updates(log, 3), updates(log, 5)):
        print(a, b, log.entries[0])
        break
    print(log.entries[0])
    print([log.entries[0] for n in updates(log, 7)])
"""
    expected = "0 1 1\n1 2 2\n-1\n3 5 5\n-3\n[7, 8]\n"
    assert run(tmp_path, program) == (0, expected, "")


@pytest.mark.parametrize("plain", ["", "all"])
def test_closing_runs_what_an_endless_loop_leaves(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, plain: str
):
    """The `finally` may change what the caller has, and what the loop went through."""
    monkeypatch.setenv("CARNELIAN_PLAIN", plain)
    program = """class Log:
    lines: list[str]


def count(mutable log: Log) -> yield int:
    n = 0
    try:
        while True:
            yield n
            n += 1
    finally:
        log.lines.append(f"left at {n}")


def drain(mutable xs: list[int]) -> yield int:
    try:
        for x in xs:
            yield x
    finally:
        xs.clear()


def main():
    log = Log([])
    g = count(log)
    print(next(g), next(g))
    g.close()
    print(log.lines)

    xs = [1, 2, 3]
    h = drain(xs)
    print(next(h))
    h.close()
    print(xs)
"""
    assert run(tmp_path, program) == (0, "0 1\n['left at 1']\n1\n[]\n", "")


ENDS = """from rust.std.fs import File, read_to_string, remove_file
from rust.std.io import BufWriter, Write


def count() -> yield str:
    try:
        yield "x"
        yield "y"
    finally:
        print("closed")


def nothing(mutable out: BufWriter[File], text: str) -> int raise ParseError:
    out.write_all(text.encode()) or stop
    return int(text) or raise


def buffered(path: str) -> int:
    try:
        out = BufWriter(File.create(path) or stop)
        return nothing(out, "abc")
    except ParseError:
        print("read", read_to_string(path) or stop)
        return -1


def walked() -> int:
    try:
        it = count()
        return int(next(it, "none"))
    except ParseError:
        print("except")
        return -3


def straight() -> int:
    try:
        return int(next(count(), "none"))
    except ParseError:
        print("except")
        return -4


def main():
    path = "ends_before.txt"
    print(buffered(path))
    remove_file(path) or stop
    print(walked())
    print(straight())
"""


@pytest.mark.parametrize("plain", ["", "all"])
def test_what_a_try_began_ends_before_its_except(tmp_path: Path, monkeypatch, plain: str):
    """A file has all that was written to it, and a generator runs its `finally`."""
    monkeypatch.setenv("CARNELIAN_PLAIN", plain)
    expected = "read abc\n-1\nclosed\nexcept\n-3\nclosed\nexcept\n-4\n"
    assert run(tmp_path, ENDS) == (0, expected, "")
