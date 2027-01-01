"""Workers borrow ordinary parameters or return the original with the result."""

import subprocess
import sys
from pathlib import Path

from test_crate_workers import refused
from test_run import run

WORK = """from rust.std.thread import spawn


def record(mutable xs: list[int]) -> int:
    xs.append(7)
    return len(xs)


def main():
    xs = [2, 3]
    job = spawn(lambda: record(xs))
    n = job.join() or stop
    print(n, xs)
"""


def explain(folder: Path) -> str:
    """Ask the compiler which path it chose for this file."""
    return subprocess.check_output(
        [sys.executable, "-m", "carnelian", "explain", "main.crn"], cwd=folder, text=True
    )


def test_explain_in_source_order(tmp_path: Path):
    """Worker choices and scans appear together in source order, not in analysis order."""
    code = WORK.replace("    job =", '    text = "abc"\n    print(text[1])\n    job =')
    code += """    reader = spawn(lambda: len(xs))
    print(xs)
    count = reader.join() or stop
    print(count)
"""
    (tmp_path / "main.crn").write_text(code, encoding="utf-8")
    notes = explain(tmp_path)
    assert notes.index("counts characters") < notes.index("worker takes") < notes.index("one Arc")


def test_return_owner(tmp_path: Path):
    """Join recovers an input, not a snapshot; a replacement is a different binding."""
    assert run(tmp_path, WORK) == (0, "3 [2, 3, 7]\n", "")
    assert "1 returned on success" in explain(tmp_path)
    rebound = WORK.replace("    n =", "    xs = [12]\n    n =")
    assert run(tmp_path, rebound) == (0, "3 [12]\n", "")
    bare = WORK.replace(" -> int", "").replace("    return len(xs)\n", "")
    bare = bare.replace("n = job", "job").replace("print(n, xs)", "print(xs)")
    assert run(tmp_path, bare) == (0, "[2, 3, 7]\n", "")


def test_overlapping_readers(tmp_path: Path):
    """Several simultaneous readers only clone handles; after both joins the list can change."""
    code = """from rust.std.thread import spawn


def main():
    words = [2, 3]
    first = spawn(lambda: len(words))
    second = spawn(lambda: sum(words))
    print(words)
    n = first.join() or stop
    total = second.join() or stop
    words.append(4)
    print(n, total, words)
"""
    assert run(tmp_path, code) == (0, "[2, 3]\n2 5 [2, 3, 4]\n", "")
    note = explain(tmp_path)
    assert "`words` is read by first, second, the caller" in note and "one Arc allocation" in note
    refused(
        tmp_path,
        code.replace("    total =", "    words.append(0)\n    total ="),
        "wait for `second`",
    )


def test_methods_on_shared_data(tmp_path: Path):
    """A read of a record can invoke user code, provided no path can change that record."""
    code = """from rust.std.thread import spawn


class Team:
    names: str

    def __len__(self) -> int:
        return len(self.names)

    def __str__(self) -> str:
        return self.names

    def __eq__(self, other: Team) -> bool:
        return len(self.names) == len(other.names)

    @property
    def count(self) -> int:
        return len(self.names)

    def number(self) -> int:
        return len(self.names)

    def bump(mutable self) -> int:
        self.names += "!"
        return len(self.names)


def change(mutable item: Team) -> int:
    return item.bump()


def main():
    team = Team("abc")
    job = spawn(lambda: len(team))
    print(team.names)
    n = job.join() or stop
    print(n)
"""
    for op, want in [
        ("len(team)", "3"),
        ("team.number()", "3"),
        ("team.count", "3"),
        ("str(team)", "abc"),
        ('team == Team("xyz")', "True"),
    ]:
        assert run(tmp_path, code.replace("len(team)", op)) == (0, f"abc\n{want}\n", "")
    sole = code.replace("    print(team.names)\n", "").replace("print(n)", "print(n, team.names)")
    assert run(tmp_path, sole) == (0, "3 abc\n", "")
    assert "Arc allocation" not in explain(tmp_path)
    assert run(tmp_path, sole.replace("len(team)", "team.bump()")) == (0, "4 abc!\n", "")
    scope = code.split("    job =")[0] + """    together:
        a = team.number()
        b = len(team)
    print(a, b)
"""
    assert run(tmp_path, scope) == (0, "3 3\n", "")
    for op in ("team.bump()", "change(team)"):
        refused(tmp_path, code.replace("len(team)", op), "given to a task")
        refused(tmp_path, code.replace("print(team.names)", f"print({op})"), "wait for `job`")


def test_readers_stay_read_only(tmp_path: Path):
    """A branch or alias cannot erase the worker's read, nor can replacing its handle."""
    start = WORK.split("    job =")[0] + "    job = spawn(lambda: len(xs))\n"
    after = "    n = job.join() or stop\n    xs.append(8)\n    print(n, xs)\n"
    read = "    if len(xs) > 0:\n        print(xs)\n"
    assert run(tmp_path, start + read + after) == (0, "[2, 3]\n2 [2, 3, 8]\n", "")
    refused(tmp_path, start + read.replace("print(xs)", "xs.append(0)") + after, "wait for `job`")
    refused(tmp_path, start + "    other = xs\n    other.append(0)\n" + after, "wait for `job`")
    refused(tmp_path, start + "    job = spawn(lambda: 42)\n" + after, "replace a job")


def test_forwarding_reader(tmp_path: Path):
    """Every step of a call chain borrows, even with a recursive edge."""
    code = """from rust.std.thread import spawn


def total(xs: list[int]) -> int:
    return sum(xs)


def middle(xs: list[int]) -> int:
    if total(xs) < 0:
        return -total(xs)
    return total(xs) + 1


def count(xs: list[int], n: int) -> int:
    if n == 0:
        return middle(xs)
    return count(xs, n - 1) + 1


def main():
    xs = [1, 2, 3]
    together:
        a = count(xs, 2)
        b = middle(xs)
    job = spawn(lambda: middle(xs) + 1)
    assert total(xs) == 6
    c = middle(xs)
    d = job.join() or stop
    print(a, b, c, d)
"""
    assert run(tmp_path, code) == (0, "9 7 7 8\n", "")


def test_worker_data_cannot_be_retained(tmp_path: Path):
    """Calls, comparisons and branches cannot turn worker data into a local pointer."""
    code = """from rust.std.thread import spawn


def keep(mutable box: list[list[int]], xs: list[int]):
    box.append(xs)


def main():
    xs = [1, 2]
    box: list[list[int]] = []
    job = spawn(lambda: len(xs))
    print(xs)
    n = job.join() or stop
    print(n)
"""
    refused(tmp_path, code.replace("print(xs)", "keep(box, xs)"), "`keep` may keep")
    for use in ("print(xs is xs)", "alias = xs if True else [1]", "pair = (xs, 1)"):
        refused(tmp_path, code.replace("print(xs)", use), "in use by a worker")
    sole = code.replace("    print(xs)\n", "").replace("len(xs)", "xs is xs")
    refused(tmp_path, sole, "in use by a worker")


def test_local_field_is_named(tmp_path: Path):
    """Sending a record also needs a safe representation for its contents."""
    code = """from rust.std.thread import spawn


class Team:
    names: list[str]

    def __len__(self) -> int:
        return len(self.names)


def main():
    team = Team(["Ann"])
    job = spawn(lambda: len(team))
    print(team.names)
    print(job.join() or stop)
"""
    refused(tmp_path, code, "`team.names` (list[str]) cannot be shared")


def test_ordinary_record(tmp_path: Path):
    """Concurrent shared reads and a later exclusive worker use the same record."""
    code = """from rust.std.thread import spawn


class Score:
    n: int


def add(mutable s: Score) -> int:
    s.n += 2
    return s.n


def read(s: Score) -> int:
    return s.n


def main():
    s = Score(7)
    together:
        a = read(s)
        b = read(s)
    job = spawn(lambda: add(s))
    c = job.join() or stop
    print(a, b, c, s.n)
"""
    assert run(tmp_path, code) == (0, "7 7 9 9\n", "")
    assert "borrows data" in explain(tmp_path)
    refused(tmp_path, code.replace("a = read(s)", "a = add(s)"), "one changes it")


def test_error_keeps_the_work_done(tmp_path: Path):
    """An ordinary worker error does not roll back changes made before it was raised."""
    code = """class Failed(Exception):
    pass


def start(mutable xs: list[int]) -> int raise Failed:
    xs.append(9)
    raise Failed()


def other() -> int:
    return 4


def main():
    xs = [2]
    try:
        together:
            n = start(xs) or raise
            m = other()
        print(n, m)
    except Failed:
        print(xs)
    print(xs)
"""
    assert run(tmp_path, code) == (0, "[2, 9]\n[2, 9]\n", "")
    header = "from rust.std.thread import spawn\n\n\n"
    job = WORK[WORK.index("def main():") :].replace("record(xs)", "start(xs)")
    refused(tmp_path, header + code.split("def main():")[0] + job, "fallback")


def test_stopped_worker_does_not_return_stale_data(tmp_path: Path):
    """A panic has no owner payload. It must not expose an old or empty list."""
    bad = WORK.replace("return len(xs)", "return xs[10]")
    status, out, err = run(tmp_path, bad)
    assert status != 0 and not out and "thread panicked" in err and "no item 10" in err


def test_missing_wait_and_aliases(tmp_path: Path):
    """An unrelated wait, early departure or a second holder cannot revive the owner."""
    for code in [
        WORK.replace("    n =", "    print(xs)\n    n ="),
        WORK.replace("    n = job", "    x = spawn(lambda: 42)\n    n = x"),
        WORK.replace("    n =", "    if False:\n        xs = [12]\n    n ="),
        WORK.replace(
            "    n = job.join() or stop\n    print(n, xs)",
            "    try:\n        return\n    finally:\n        print(xs)",
        ),
        WORK.replace("mutable xs: list", "xs: own list"),
    ]:
        refused(tmp_path, code, "given to a task")
    alias = WORK.replace("    job =", "    others = [xs]\n    job =")
    refused(tmp_path, alias + "    print(others)\n", "still holds it")
    for value in ("[xs]", "(xs, 1)", '{"k": xs}', "lambda: len(xs)"):
        held = WORK.replace("    job =", f"    others = {value}\n    job =")
        refused(tmp_path, held, "still holds it")
