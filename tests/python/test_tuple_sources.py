"""One pass over a tuple uses the common type of the same items in a list."""

import contextlib
import io
from collections import Counter, deque
from pathlib import Path

import pytest
from test_numeric_defaults import cli


def program(folder: Path, text: str) -> Path:
    """A single-file example independent of other packages."""
    path = folder / "main.crn"
    path.write_text(text, encoding="utf-8")
    return path


def run(folder: Path, text: str, expected: str, *flags: str):
    """Check complete output, including the order of side effects."""
    result = cli(program(folder, text), "run", *flags)
    assert result.returncode == 0, result.stderr
    assert result.stdout == expected


def test_membership(tmp_path: Path):
    """Evaluate every operand once, then let equality stop at the first match."""
    run(
        tmp_path,
        """class Key:
    n: int

    def __eq__(self, other: Key) -> bool:
        print("compare", self.n, other.n)
        return self.n == other.n


def key(n: int) -> Key:
    print("key", n)
    return Key(n)


def main():
    print(key(2) in (key(1), key(2), key(3)))
    t = ("one", "two")
    print("two" in t, "three" not in t, t)
""",
        "key 2\nkey 1\nkey 2\nkey 3\ncompare 1 2\ncompare 2 2\nTrue\nTrue True ('one', 'two')\n",
    )


def test_cost(tmp_path: Path):
    """A fixed group of literal choices does not need a vector or owned strings."""
    source = program(
        tmp_path,
        """def accepts(cmd: str) -> bool:
    return cmd in ("open", "done")


def main():
    print(accepts("open"))
""",
    )
    built = cli(source, "build")
    assert built.returncode == 0, built.stderr
    body = built.stdout.split("fn accepts(")[1].split("\n}")[0]
    assert '"open"' in body and '"done"' in body
    for cost in ("vec![", "to_owned", "to_vec", ".clone(", "Vec::"):
        assert cost not in body, body
    explanation = cli(source, "explain")
    assert explanation.returncode == 0, explanation.stderr
    assert explanation.stdout.strip() == "nothing is copied"


@pytest.mark.parametrize("width", ["i64", "i32", "bigint"])
def test_project_widths(tmp_path: Path, width: str):
    """Numeric widths apply to both literal and named tuple sources."""
    run(
        tmp_path,
        """def items() -> tuple[int, int, int]:
    print("made")
    return (2, 3, 1)


def main():
    t = items()
    print(1 in t, 2 not in t, sum(t), list(t), t[1:], t[::-1])
    print(list(reversed(items())), sorted(items()), list(zip(t, t)))
    print(any(t), all(t), list(map(lambda n: n + 1, t)), list(filter(lambda n: n > 1, t)))
""",
        "made\nTrue False 6 [2, 3, 1] (3, 1) (1, 3, 2)\nmade\nmade\n"
        "[1, 3, 2] [1, 2, 3] [(2, 2), (3, 3), (1, 1)]\nTrue True [3, 4, 2] [2, 3]\n",
        "--int",
        width,
    )


def test_mutating_receiver(tmp_path: Path):
    """The receiver changes, the source tuple never does."""
    run(
        tmp_path,
        """def main():
    xs = [1]
    t = (2, 3)
    xs.extend(t)
    xs += t
    xs[1:3] = (8, 9)
    seen = {1}
    seen.update(t)
    pairs = ((1, 2), (3, 4))
    d = {0: 9}
    d.update(pairs)
    print(xs, sorted(seen), t, d[3], dict(pairs)[1])
    print("/".join(("a", "b")), b"-".join((b"a", b"b")))
""",
        "[1, 8, 9, 2, 3] [1, 2, 3] (2, 3) 4 2\na/b b'a-b'\n",
    )


def test_named_text(tmp_path: Path):
    """Look at stored and computed strings without taking a copy of each choice."""
    source = """def show(n: int) -> str:
    print(n)
    return str(n)


def main():
    choices = ("1", "2")
    print(show(1) in (show(1), show(2)))
    print(show(2) in ("1", "2"), "1" in choices, choices)
"""
    run(tmp_path, source, "1\n1\n2\nTrue\n2\nTrue True ('1', '2')\n")
    why = cli(program(tmp_path, source), "explain")
    assert why.returncode == 0 and "`choices` is copied" not in why.stdout, why.stdout


def test_standard(tmp_path: Path):
    """A consumer in the standard library can take items without making a list."""
    run(
        tmp_path,
        """from std.collections import Counter
from std.seq import reduce


def main():
    c = Counter([1, 2])
    c.update((1, 2, 2))
    print(c[1], c[2], reduce(lambda a, b: a + b, (1, 2, 3), 0))
    t = (None, 1)
    print(list(t), None in t, 1 in t, 2 in t, list(([], [1])))
""",
        "2 3 6\n[None, 1] True True False [[], [1]]\n",
    )


def test_shapes(tmp_path: Path):
    """The result type follows the selected fields, not their common type."""
    run(
        tmp_path,
        """def pair(n: int) -> tuple[int, str]:
    print(n)
    return (n, "ok")


def main():
    t = pair(1) + pair(2)
    print(t, t[-9:20:2], t[3:0:-2], t[::-1], pair(3)[0:1])
    print(sum((1, 2.5)), list((1, 2.5)))
""",
        "1\n2\n3\n(1, 'ok', 2, 'ok') (1, 2) ('ok', 'ok') ('ok', 2, 'ok', 1) (3,)\n3.5 [1.0, 2.5]\n",
    )


@pytest.mark.parametrize("view", ["", "view "])
def test_not_a_list(tmp_path: Path, view: str):
    """Only an explicit conversion passes a list across a function boundary."""
    source = f"""def total(xs: {view}list[int]) -> int:
    return sum(xs)


def main():
    t = (2, 3)
    print(total(t))
"""
    rejected = cli(program(tmp_path, source), "check")
    assert rejected.returncode == 1 and "list(t)" in rejected.stderr, rejected.stderr
    run(tmp_path, source.replace("total(t)", "total(list(t))"), "5\n")


@pytest.mark.parametrize(
    "expr,reason",
    [
        ("t[::0]", "zero"),
        ("t[n:]", "constant"),
        ("t[:n]", "constant"),
        ("t[::n]", "constant"),
        ("t[1:1]", "empty tuple"),
        ("t + t + t", "eight"),
        ('list((1, "a"))', "this list mixes types"),
        ('list([1, "a"])', "this list mixes types"),
    ],
)
def test_refused(tmp_path: Path, expr: str, reason: str):
    """Unknown positions and incompatible item types need an explanation."""
    source = f"def main():\n    t = (1, 2, 3)\n    n = 1\n    print({expr})\n"
    result = cli(program(tmp_path, source), "check")
    assert result.returncode == 1 and reason in result.stderr, result.stderr


def test_grouped_callback(tmp_path: Path):
    """An outer error clause is unambiguous after the callback's closing parenthesis."""
    source = """class CommandError(Exception):
    pass


def predicate(op: str) -> ((str) -> bool) raise CommandError:
    if op == "open":
        return lambda s: s == "open"
    raise CommandError("unknown")


def main():
    yes = predicate("open") or stop
    print(yes("open"), yes("done"))
"""
    run(tmp_path, source, "True False\n")
    bad = source.replace("((str) -> bool)", "(str) -> bool")
    result = cli(program(tmp_path, bad), "check")
    assert result.returncode == 1 and "could belong" in result.stderr, result.stderr


# Columns: list, tuple, range, dict keys, set, str, bytes, iterator.
# Each '-' also raises TypeError in Python: no length for an iterator, no backwards
# traversal for a set or iterator, no summing strings, no joining non-strings.
# A range is written directly because it is a source, not a storable local here.
SOURCES = ("[1, 2]", "(1, 2)", "range(1, 3)", "{1: 3, 2: 4}", "{1, 2}", '"ab"', 'b"ab"', "values()")
PLACES = {
    "print(KEY in xs)": "++++++++",
    "print(len(xs))": "+++++++-",
    'print("/".join(xs))': "-----+--",
    "c = Counter(xs)\n    print(c.total(), sorted(list(c.items())))": "++++++++",
    "q = Deque(xs)\n    print(q.popleft(), q.pop())": "++++++++",
    "for x in xs:\n        print(x)": "++++++++",
    "print([x for x in xs])": "++++++++",
    "print(list(enumerate(xs)))": "++++++++",
    "print(list(zip(xs, [1, 2])))": "++++++++",
    "print(list(reversed(xs)))": "++++-++-",
    "print(list(map(lambda x: x, xs)))": "++++++++",
    "print(list(filter(lambda x: x == KEY, xs)))": "++++++++",
    "print(any(xs))": "++++++++",
    "print(all(xs))": "++++++++",
    "print(sorted(xs))": "++++++++",
    "print(list(xs))": "++++++++",
    "print(sorted(set(xs)))": "++++++++",
    "print(min(xs))": "++++++++",
    "print(max(xs))": "++++++++",
    "print(sum(xs))": "+++++-++",
    "print(dict.fromkeys(xs, 0))": "++++++++",
    "out = [KEY]\n    out.extend(xs)\n    print(out)": "++++++++",
    "seen = {KEY}\n    seen.update(xs)\n    print(sorted(seen))": "++++++++",
}


@pytest.mark.parametrize("column", range(len(SOURCES)), ids=SOURCES)
def test_source_matrix(tmp_path: Path, column: int):
    """Run each admitted cell against Python; verify Python rejects every excluded cell."""
    source = SOURCES[column]
    functions = ["from std.collections import Counter, Deque\n"]
    if column == 7:
        functions.append("def values() -> yield int:\n    yield 1\n    yield 2\n")
    expected = io.StringIO()
    calls = []
    for i, (statement, row) in enumerate(PLACES.items()):
        body = statement.replace("KEY", '"a"' if column == 5 else "1")
        body = body.replace("xs", source) if column == 2 else f"xs = {source}\n    {body}"
        function = f"def cell{i}():\n    {body}\n"
        call = f"cell{i}()"
        names = {"Counter": Counter, "Deque": deque, "values": lambda: iter([1, 2])}
        if row[column] == "-":
            with pytest.raises(TypeError):
                exec(function + call, names)
            code = "\n".join(
                functions[: 2 if column == 7 else 1] + [function, f"def main():\n    {call}\n"]
            )
            result = cli(program(tmp_path, code), "run")
            assert result.returncode == 1 and "type:" in result.stderr, result.stderr
            continue
        with contextlib.redirect_stdout(expected):
            exec(function + call, names)
        functions.append(function)
        calls.append(f"    {call}")
    functions.append("def main():\n" + "\n".join(calls) + "\n")
    run(tmp_path, "\n".join(functions), expected.getvalue())
