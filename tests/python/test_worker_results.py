"""Workers return the data they made, without carrying thread-local handles."""

import subprocess
import sys
from pathlib import Path

import pytest
from crates import to_rust
from test_run import run


@pytest.mark.parametrize("qualifier", ["", "own "])
def test_lists_from_all_jobs(tmp_path: Path, qualifier: str):
    """The same producer runs in the caller, a block, a batch and an independent thread."""
    code = f"""from rust.std.thread import spawn


def make(p: str) -> {qualifier}list[str]:
    return [p]


def main():
    together:
        a = make("one")
        b = make("two")
    rows = [make(p) together for p in ["three", "four"]]
    handle = spawn(lambda: make("five"))
    other = handle
    last = other.join() or stop
    print(a, b, rows, last)
"""
    assert run(tmp_path, code) == (0, "['one'] ['two'] [['three'], ['four']] ['five']\n", "")
    rust = to_rust(tmp_path / "main.crn")
    assert "-> Vec<String>" in rust and "Result<Vec<String>" in rust
    assert "take_shared(" not in rust and "try_unwrap(" not in rust
    if not qualifier:
        assert "pub fn make(p: &str) -> crn::Shared<Vec<String>>" in rust
    explained = subprocess.run(
        [sys.executable, "-m", "carnelian", "explain", "main.crn"],
        cwd=tmp_path,
        check=True,
        text=True,
        capture_output=True,
    )
    for line in (10, 12, 13):
        assert (
            f"main.crn:{line}: `make` hands its result back" in explained.stdout + explained.stderr
        )


def test_fallible_batch(tmp_path: Path):
    """The list of each file is delivered in input order, with the same error on failure."""
    code = """from rust.std.fs import read_to_string


def todos(path: str) -> list[str] raise IoError:
    text = read_to_string(path) or raise
    return [line.strip() for line in text.splitlines() if "TODO" in line]


def main() raise:
    for row in [todos(path) together for path in ["z", "a"]] or raise:
        print(row)
"""
    (tmp_path / "z").write_text("TODO tea\nskip\nTODO milk\n")
    (tmp_path / "a").write_text("  TODO bread\n")
    assert run(tmp_path, code) == (0, "['TODO tea', 'TODO milk']\n['TODO bread']\n", "")
    assert "Result<Vec<String>" in to_rust(tmp_path / "main.crn")
    failing = code.replace('"a"', '"absent"')
    sequential = run(tmp_path, failing.replace(" together for", " for"))
    assert sequential[0] == 1 and not sequential[1] and sequential[2], sequential
    assert run(tmp_path, failing) == sequential


JOBS = [
    '    together:\n        a = make("tea")\n        b = make("milk")\n    print(len(b))',
    '    rows = [make(p) together for p in ["milk", "tea"]]\n'
    "    a = rows[1]\n    print(len(rows[0]))",
    '    task = spawn(lambda: make("tea"))\n    a = task.join() or stop\n    print(len(a))',
]


@pytest.mark.parametrize("job", JOBS, ids=["block", "batch", "spawn"])
@pytest.mark.parametrize("repeated", [True, False])
def test_tree_or_repeated_path(tmp_path: Path, job: str, repeated: bool):
    """Only the repeated reference, not a second local name, forbids the handoff."""
    start = "from rust.std.thread import spawn\n\n\n" if "spawn" in job else ""
    second = "alias" if repeated else 'Todo("coffee")'
    code = start + f"""class Todo:
    text: str


def make(p: str) -> list[Todo]:
    item = Todo(p)
    alias = item
    return [alias, {second}]


def main():
{job}
    print(a[0].text, a[1].text)
"""
    status, output, why = run(tmp_path, code)
    if repeated:
        assert status == 1 and "result[0]" in why and "result[1]" in why, why
        assert "make a separate one" in why and "run the calls in order" in why
    else:
        assert (status, output, why) == (0, "2\ntea coffee\n", "")
        rust = to_rust(tmp_path / "main.crn")
        assert "-> Vec<Todo>" in rust
        assert "take_shared(" not in rust and "try_unwrap(" not in rust


def test_record_tuple_and_list(tmp_path: Path):
    """Nested results acquire their local handles only on the receiving side."""
    code = """from rust.std.thread import spawn


class Notes:
    labels: list[str]


def record(p: str) -> Notes:
    return Notes([p])


def pair(p: str) -> tuple[int, list[str]]:
    return (2, [p])


def nested(p: str) -> list[list[str]]:
    return [[p]]


def main():
    together:
        a = record("tea")
        b = pair("milk")
        c = record("bread")
    task = spawn(lambda: nested("cake"))
    d = task.join() or stop
    print(a.labels[0], b[1][0], c.labels[0], d[0][0])
"""
    assert run(tmp_path, code) == (0, "tea milk bread cake\n", "")
    rust = to_rust(tmp_path / "main.crn")
    assert "-> (Vec<String>,)" in rust
    assert "-> (i64, Vec<String>)" in rust and "-> Vec<Vec<String>>" in rust


@pytest.mark.parametrize(
    "source",
    [
        "    return seen",
        "    if len(seen) == 0:\n        return seen\n    return [1]",
        "    result = [1]\n    seen.append(result)\n    return result",
    ],
)
def test_result_kept_outside(tmp_path: Path, source: str):
    """No success path may leave a handle in an input or return a borrowed list."""
    published = "append" in source
    param = "mutable seen: list[list[int]]" if published else "seen: list[int]"
    initial = "[[1]]" if published else "[1]"
    code = f"""def make({param}) -> list[int]:
{source}


def other() -> int:
    return 7


def main():
    seen = {initial}
    together:
        a = make(seen)
        b = other()
    print(a, b, seen)
"""
    status, _, why = run(tmp_path, code)
    assert status == 1 and "cannot hand its result" in why and "outside" in why, why


def test_inline_job(tmp_path: Path):
    """The body of a spawn callback can build its own list without a named producer."""
    code = """from rust.std.thread import spawn


def square(n: int) -> int:
    return n * n


def main():
    chunk = [2, 3, 5]
    job = spawn(lambda: [square(n) for n in chunk])
    print(job.join() or stop)
"""
    assert run(tmp_path, code) == (0, "[4, 9, 25]\n", "")


def test_block_needs_a_call(tmp_path: Path):
    """An expression without its own job needs a call in a synchronous block."""
    code = """def main():
    together:
        row = [n * n for n in range(3)]
        size = len([1])
    print(row, size)
"""
    status, _, why = run(tmp_path, code)
    assert status == 1 and "= return the comprehension" in why and "row = make_items(...)" in why


def test_work_per_round(tmp_path: Path):
    """A new object made on each round has no alias in earlier rows."""
    code = """class Item:
    n: int


def make(n: int) -> list[Item]:
    rows: list[Item] = []
    for i in range(n):
        one = Item(i)
        rows.append(one)
    rows.reverse()
    return rows


def main():
    together:
        a = make(2)
        b = make(3)
    a[0].n = 9
    print(a[0].n, a[1].n, b[0].n)
"""
    assert run(tmp_path, code) == (0, "9 0 2\n", "")
    rust = to_rust(tmp_path / "main.crn")
    assert "-> Vec<Item>" in rust and "take_shared(" not in rust
    shared = code.replace(
        "    for i in range(n):\n        one = Item(i)", "    one = Item(0)\n    for i in range(n):"
    )
    status, _, why = run(tmp_path, shared)
    assert status == 1 and "rows.append(one)" in why and "inside the loop" in why, why
    later = code.replace("rows.append(one)", "rows.append(one)\n        print(one.n)")
    status, _, why = run(tmp_path, later)
    assert status == 1 and "print(one.n)" in why and "finish using" in why, why


def test_borrow_and_handoff(tmp_path: Path):
    """A single entry borrows a list and returns a tuple with an independent list."""
    code = """def pair(xs: list[int], k: int) -> tuple[int, list[int]]:
    return (len(xs), [n + k for n in xs])


def main():
    data = [1, 2, 3]
    together:
        a = pair(data, 10)
        b = pair(data, 20)
    print(a, b, data)
"""
    assert run(tmp_path, code) == (0, "(3, [11, 12, 13]) (3, [21, 22, 23]) [1, 2, 3]\n", "")


@pytest.mark.parametrize("ty, data", [("dict[str, int]", '{"a": 1}'), ("set[int]", "{1}")])
def test_worker_repair_names_source_function(tmp_path: Path, ty: str, data: str):
    """A repair for a borrowed input names the declaration the caller can edit."""
    code = f"""def make(xs: {ty}) -> list[int]:
    return [len(xs)]


def main():
    data = {data}
    together:
        a = make(data)
        b = make(data)
    print(a, b)
"""
    status, _, why = run(tmp_path, code)
    assert status == 1 and "__worker_" not in why, why
    assert f"in `make`, write `xs: view {ty}`" in why, why
    assert run(tmp_path, code.replace("xs: ", "xs: view ")) == (0, "[1] [1]\n", "")


def test_join_handle_leaves(tmp_path: Path):
    """A caller that could pass a handle out cannot change its public payload type."""
    code = """from rust.std.thread import JoinHandle, spawn


def make() -> list[list[int]]:
    return [[1]]


def start() -> JoinHandle[list[list[int]]]:
    return spawn(lambda: make())


def main():
    print(start().join() or stop)
"""
    status, _, why = run(tmp_path, code)
    assert status == 1 and "cannot cross threads" in why and "__worker_" not in why, why


def test_block_question(tmp_path: Path):
    """A result binding does not shadow the name in its own question mark expression."""
    code = """class Bad(Exception):
    msg: str


def make(n: int) -> list[int] raise Bad:
    if n < 0:
        raise Bad("negative")
    return [n]


def main() raise:
    together:
        a = make(1) or raise
        b = make(2) or raise
        c = make(3) or raise
    print(a, b, c)
"""
    assert run(tmp_path, code) == (0, "[1] [2] [3]\n", "")


@pytest.mark.parametrize(
    "body, result, reason",
    [
        ("ys = xs\n    print(xs)\n    return ys", "list[int]", "finish using"),
        ("ys = xs\n    xs.append(3)\n    return ys", "list[int]", "finish using"),
        ("ys = xs\n    return [ys, xs]", "list[list[int]]", "same object"),
        (
            "out: list[list[int] | None] = [xs, None]\n    print(xs)\n    return out",
            "list[list[int] | None]",
            "finish using",
        ),
        (
            "out: list[list[int] | None] = []\n    for i in range(n):\n"
            "        out.append(xs)\n    return out",
            "list[list[int] | None]",
            "inside the loop",
        ),
        ("return [xs for i in range(n)]", "list[list[int]]", "inside the loop"),
    ],
)
def test_routes_to_one_object(tmp_path: Path, body: str, result: str, reason: str):
    """Changing the route to a list never makes a new list."""
    creation = "[0] * n" if "for i in range" in body else "[n]"
    code = f"""def make(n: int) -> {result}:
    xs = {creation}
    {body}


def main():
    together:
        a = make(2)
        b = make(3)
    print(a, b)
"""
    status, _, why = run(tmp_path, code)
    assert status == 1 and reason in why and "__worker_" not in why, why


def test_mixed_fields(tmp_path: Path):
    """Receiving a record gives only its shared fields new handles."""
    code = """from rust.std.thread import spawn


class Notes:
    saved: own list[str]
    labels: list[str]


def make(p: str) -> Notes:
    return Notes([p], [p])


def main():
    job = spawn(lambda: Notes(["a"], ["b"]))
    x = job.join() or stop
    rows = [make(p) together for p in ["c", "d"]]
    print(x.saved[0], x.labels[0], rows[0].saved[0], rows[1].labels[0])
"""
    assert run(tmp_path, code) == (0, "a b c d\n", "")


def test_fill_nested_objects(tmp_path: Path):
    """A projected field belongs to the same tree, even after a list insertion."""
    code = """class Cell:
    value: int


class Row:
    name: str
    cells: list[Cell] = []
    labels: list[str] = []


class Book:
    rows: list[Row] = []


def make(n: int) -> Book:
    book = Book()
    book.rows.append(Row("row"))
    for i in range(n):
        cell = Cell(i)
        book.rows[0].cells.append(cell)
        book.rows[0].labels.append(f"cell {i}")
    return book


def main():
    together:
        a = make(2)
        b = make(3)
    print(a.rows[0].labels, b.rows[0].cells[2].value)
"""
    assert run(tmp_path, code) == (0, "['cell 0', 'cell 1'] 2\n", "")
    repeated = code.replace(
        ".append(cell)", ".append(cell)\n        book.rows[0].cells.append(cell)"
    )
    status, _, why = run(tmp_path, repeated)
    assert status == 1 and "same object" in why, why


def test_sort_filled_records(tmp_path: Path):
    """Workers can fill, sort and hand over their own records."""
    code = """class Row:
    name: str
    cells: list[int] = []
    scores: dict[str, int] = {}


def make(n: int) -> list[Row]:
    rows: list[Row] = []
    for i in range(n):
        row = Row(f"row {i}")
        row.cells.append(i)
        row.scores["value"] = 2 * i
        rows.append(row)
    rows.sort(key=lambda row: row.name, reverse=True)
    return rows


def main():
    for rows in [make(n) together for n in range(1, 3)]:
        print(rows[0].cells, rows[0].scores["value"])
"""
    assert run(tmp_path, code) == (0, "[0] 0\n[1] 2\n", "")


@pytest.mark.parametrize(
    "update, expected",
    [
        ("rows[0].append(len(rows[0]))", "[[1, 1], [2]]\n"),
        ("rows[0].append(rows[1][0])", "[[1, 2], [2]]\n"),
        ("rows[at(0)].append(rows[at(1)][0])", "0\n1\n[[1, 2], [2]]\n"),
    ],
)
def test_worker_update_reads(tmp_path: Path, update: str, expected: str):
    """Read argument values before the write, evaluating both indices exactly once."""
    code = f"""def at(n: int) -> int:
    print(n)
    return n


def make() -> list[list[int]]:
    rows = [[1], [2]]
    {update}
    return rows


def other() -> int:
    return 2


def main():
    together:
        a = make()
        b = other()
    print(a)
"""
    assert run(tmp_path, code) == (0, expected, "")


def test_worker_update_field(tmp_path: Path):
    """A field can supply its own length in an argument or a key."""
    code = """class Team:
    people: list[str]
    score: dict[str, int]


def load() -> Team:
    team = Team(["a"], {})
    team.people.append(f"n={len(team.people)}")
    team.score[f"k{len(team.score)}"] = 1
    return team


def main():
    together:
        a = load()
        b = load()
    print(a.people, b.score)
"""
    assert run(tmp_path, code) == (0, "['a', 'n=1'] {'k0': 1}\n", "")


def test_worker_update_order(tmp_path: Path):
    """The original bounds check precedes the argument. Changing the owner is rejected."""
    code = """def load() -> list[list[int]]:
    rows = [[1], [2]]
    rows[5].append(rows[9][0])
    return rows


def main():
    together:
        a = load()
        b = load()
    print(a, b)
"""
    serial = code.replace(
        "    together:\n        a = load()\n        b = load()", "    a = load()\n    b = load()"
    )
    status, _, why = run(tmp_path, code)
    assert status != 0 and "item 5" in why and "__worker_" not in why, why
    assert why.splitlines()[-1] == run(tmp_path, serial)[2].splitlines()[-1]
    changed = code.replace("rows[5].append(rows[9][0])", "rows[0].append(rows.pop()[0])")
    status, _, why = run(tmp_path, changed)
    assert status == 1 and "cannot hand its result" in why and "rows.pop()" in why, why


def test_grid_updates(tmp_path: Path):
    """A fresh repeated row is independent on each iteration, but a repeated list is not."""
    code = """def grid(n: int) -> list[list[int]]:
    rows = [[0] * n for i in range(n)]
    for i in range(1, n):
        for j in range(n):
            rows[i][j] = rows[i - 1][j] + 1
        rows[i][i] += rows[i][0]
    return rows


def main():
    print([grid(n) together for n in [2, 3]])
"""
    assert run(tmp_path, code) == (0, "[[[0, 0], [1, 2]], [[0, 0, 0], [1, 2, 1], [2, 3, 4]]]\n", "")
    shared = code.replace("[[0] * n for i in range(n)]", "[[0] * n] * n")
    status, _, why = run(tmp_path, shared)
    assert status == 1 and "every item would be one and the same" in why, why


def test_update_grouped_values(tmp_path: Path):
    """Dictionary values are local lists, in first-key order, also on an independent thread."""
    code = """from rust.std.thread import spawn


def group(n: int) -> dict[str, list[int]]:
    groups: dict[str, list[int]] = {}
    for i in range(n):
        key = "z" if i % 2 == 0 else "a"
        if key not in groups:
            groups[key] = []
        groups[key].append(i)
        groups[key][0] += 1
    return groups


def counts() -> dict[str, int]:
    found: dict[str, int] = {}
    for key in ["z", "a", "z"]:
        found[key] = found.get(key, 0) + 1
    return found


def main():
    job = spawn(lambda: group(3))
    together:
        a = counts()
        b = group(0)
    groups = job.join() or stop
    groups["z"].append(9)
    print(groups, a, b)
"""
    assert run(tmp_path, code) == (0, "{'z': [2, 2, 9], 'a': [2]} {'z': 2, 'a': 1} {}\n", "")


def test_repeat_and_extend_values(tmp_path: Path):
    """Tuples with text, numbers and booleans do not retain any part of a result."""
    code = """def make(n: int) -> dict[str, list[tuple[str, int, bool]]]:
    rows = {"first": [("a", 1, False)] * n, "second": [("b", 2, True)]}
    rows["first"].extend([rows["second"][0]])
    return rows


def main():
    together:
        a = make(1)
        b = make(0)
    print(a["first"], b["first"])
"""
    expected = "[('a', 1, False), ('b', 2, True)] [('b', 2, True)]\n"
    assert run(tmp_path, code) == (0, expected, "")


@pytest.mark.parametrize(
    "ty, result",
    [
        ("dict[str, list[int]]", '{"a": xs, "b": xs}'),
        ("list[tuple[str, list[int]]]", '[("a", xs)] * n'),
        ("list[list[int]]", "[xs for i in range(n)]"),
    ],
)
def test_scalar_collection_is_not_a_scalar(tmp_path: Path, ty: str, result: str):
    """A list keeps its own identity even if all of its items are numbers."""
    code = f"""def make(n: int) -> {ty}:
    xs = [0] * n
    return {result}


def main():
    together:
        a = make(2)
        b = make(3)
    print(a, b)
"""
    status, _, why = run(tmp_path, code)
    reason = "every item would be one and the same" if "* n" in result else "cannot hand its result"
    assert status == 1 and reason in why, why
