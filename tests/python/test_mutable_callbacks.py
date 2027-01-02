"""Permissions of stored callbacks, their callers, and the spelling of void results."""

import subprocess
import sys
from pathlib import Path

import pytest
from crates import to_rust
from test_crate_workers import refused
from test_run import run
from test_worker_owners import explain

RULES = """class Result:
    score: int = 0


def bump(mutable result: Result) -> None:
    result.score += 2


def adder(n: int) -> (mutable Result) -> None:
    def act(mutable r: Result) -> None:
        r.score += n
    return act


def apply(mutable r: Result, change: (mutable Result)) -> None:
    change(r)


"""


def test_actions_cross_files(tmp_path: Path):
    """A signature retains its permissions in fields, collections and a caller in another file."""
    (tmp_path / "actions.crn").write_text(RULES, encoding="utf8")
    code = """from .actions import Result, bump, adder, apply


class Rule:
    change: (mutable Result) -> None


def fire(mutable r: Result):
    rule = Rule(adder(3))
    rule.change(r)
    actions: list[(mutable Result)] = [bump, lambda mutable x: bump(x)]
    for act in actions:
        apply(r, act)


def main():
    result = Result()
    fire(result)
    print(result.score)
"""
    assert run(tmp_path, code) == (0, "7\n", "")
    refused(tmp_path, code.replace("fire(mutable r", "fire(r"), "mutable r: Result")
    refused(
        tmp_path, code.replace("change: (mutable Result)", "change: (Result)"), "mutable Result"
    )


def test_alias_between_capture_and_argument(tmp_path: Path):
    """One object is reached through the callback and through its argument, in two ways."""
    code = RULES + """def main():
    r = Result()
    def add(mutable target: Result):
        target.score += r.score + 3
    def through(mutable rows: list[Result]):
        rows[0].score += r.score + 3
    fn: (mutable Result) = add
    many: (mutable list[Result]) = through
    rows = [r]
    fn(r)
    many(rows)
    fn(rows[0])
    print(r.score, rows[0].score)
"""
    assert run(tmp_path, code) == (0, "21 21\n", "")


def test_recursive_action(tmp_path: Path):
    """An inner function can write an argument again on a recursive call."""
    code = RULES + """def main():
    def act(mutable r: Result, n: int):
        if n > 0:
            bump(r)
            act(r, n - 1)
    r = Result()
    act(r, 3)
    print(r.score)
"""
    assert run(tmp_path, code) == (0, "6\n", "")


@pytest.mark.parametrize(
    ("source", "why"),
    [
        ("f: (Result) = bump", "mutable Result"),
        ("f: (mutable Result) = lambda r: bump(r)", "lambda mutable r:"),
        ("f: (Result) = lambda mutable r: bump(r)", "mutable Result"),
        ("f: (mutable int) = lambda mutable n: print(n)", "never changes"),
        (
            "f: (mutable Result) -> int = lambda mutable r: r.score\n    sorted([Result()], key=f)",
            "a `key` cannot change",
        ),
        ("sorted([Result()], key=lambda mutable r: r.score)", "a `key` cannot change"),
        ("list(map(lambda mutable r: r.score, [Result()]))", "read-only"),
    ],
)
def test_invalid_permissions(tmp_path: Path, source: str, why: str):
    """The body cannot inherit permission from the expected type; implicit calls only read."""
    refused(tmp_path, RULES + "def main():\n    " + source + "\n", why)


def test_callback_effects_follow_aliases(tmp_path: Path):
    """An unknown callback may retain another input, even when its result is ignored."""
    code = RULES + """def store(mutable bag: list[Result], r: Result):
    bag.append(r)


def act(r: Result, f: (mutable list[Result], Result)):
    bag: list[Result] = []
    f(bag, r)
    bump(bag[0])


def main():
    r = Result()
    act(r, store)
    print(r.score)
"""
    refused(tmp_path, code, "mutable r: Result")
    fixed = code.replace("def act(r:", "def act(mutable r:")
    assert run(tmp_path, fixed) == (0, "2\n", "")


def test_permissions_are_invariant_in_lists(tmp_path: Path):
    """A writable list cannot be used to put an action among read-only callbacks."""
    code = RULES + """def put(mutable actions: list[(mutable Result)]):
    actions.append(bump)


def main():
    ops: list[(Result)] = []
    put(ops)
"""
    refused(tmp_path, code, "list[(mutable Result)]")
    refused(tmp_path, "export apply to python\n\n" + RULES, "Python does not give or take")


def test_callback_adapters(tmp_path: Path):
    """An error needs a reborrow, whereas a class keeps the same pointer signature."""
    plain = RULES + """def read(r: Result) -> int:
    return r.score


def main():
    f: (mutable Result) -> int = read
    r = Result(7)
    print(f(r))
"""
    assert run(tmp_path, plain) == (0, "7\n", "")
    assert "callback wrapper" not in explain(tmp_path)
    error = plain.replace("class Result:", "class Result(Exception):").replace(
        "score: int = 0", "score: int"
    )
    assert run(tmp_path, error) == (0, "7\n", "")
    assert "callback wrapper" in explain(tmp_path)
    changed = error.replace(
        "    print(f(r))", "    increase = adder(4)\n    increase(r)\n    print(f(r))"
    )
    assert run(tmp_path, changed) == (0, "11\n", "")


def test_deep_copy_of_actions_on_errors(tmp_path: Path):
    """Copying an action keeps it callable with a fresh mutable reference at every call."""
    code = """class Problem(Exception):
    score: int


class Handler:
    act: (mutable Problem) -> int


def bump(mutable e: Problem) -> int:
    e.score += 3
    return e.score


def touch(mutable e: ValueError) -> str:
    return str(e)


def main():
    actions: list[(mutable Problem) -> int] = [bump]
    copied = clone(actions)
    handler = clone(Handler(bump))
    e = Problem(1)
    print(copied[0](e), handler.act(e), e.score)
    readers: list[(mutable ValueError) -> str] = [touch]
    other = clone(readers)
    problem = ValueError("ok")
    print(other[0](problem))
"""
    assert run(tmp_path, code) == (0, "4 7 7\nok\n", "")


def test_stored_parts_need_matching_rust_signatures(tmp_path: Path):
    """An adapter can be inserted for a literal part, but not inside an existing tuple."""
    code = """class Problem(Exception):
    n: int


def read(e: Problem) -> int:
    return e.n


def use_pair(pair: tuple[(mutable Problem) -> int, int], mutable e: Problem) -> int:
    return pair[0](e)


def main():
    pair: tuple[(Problem) -> int, int] = (read, 1)
    e = Problem(4)
    print(use_pair(pair, e))
"""
    refused(tmp_path, code, "tuple[(mutable Problem)")
    literal = code.replace("    pair: tuple[(Problem) -> int, int] = (read, 1)\n", "")
    assert run(tmp_path, literal.replace("use_pair(pair, e)", "use_pair((read, 1), e)")) == (
        0,
        "4\n",
        "",
    )
    assert "callback wrapper" in explain(tmp_path)


@pytest.mark.parametrize("base", ["", "(Exception)"])
def test_callback_types_in_generic_fields(tmp_path: Path, base: str):
    """A conversion cannot give a writable alias permission to replace a read-only callback."""
    code = f"""class Item{base}:
    score: int


class Box[T]:
    item: T


def read(r: Item):
    print(r.score)


def write(mutable r: Item):
    r.score += 1


def replace(mutable b: Box[(mutable Item)]):
    b.item = write


def main():
    b: Box[(Item)] = Box(read)
    replace(b)
"""
    refused(tmp_path, code, "Box[(mutable Item)]")


def test_group_one_function_type(tmp_path: Path):
    """Grouping applies equally to a result, parameter, field, alias, item or optional callback."""
    code = """type Test = ((str) -> bool)


class Rule:
    check: ((str) -> bool)


def make(key: str) -> (((str) -> bool)):
    return lambda s: s == key


def apply(test: ((str) -> bool), text: str) -> bool:
    return test(text)


def maybe(test: ((str) -> bool) | None) -> bool:
    if test is None:
        return False
    return test("a")


def main():
    test: Test = make("a")
    rule = Rule(test)
    checks: list[((str) -> bool)] = [rule.check, make("b")]
    print(apply(checks[0], "a"), apply(checks[1], "a"))
    print(maybe(test), maybe(None))
"""
    path = tmp_path / "main.crn"
    path.write_text(code, encoding="utf8")
    before = to_rust(path)
    command = [sys.executable, "-m", "carnelian", "format"]
    subprocess.run([*command, path.name], cwd=tmp_path, check=True)
    subprocess.run([*command, "--check", path.name], cwd=tmp_path, check=True)
    formatted = path.read_text(encoding="utf8")
    assert "test: ((str) -> bool) | None" in formatted
    assert to_rust(path) == before
    assert run(tmp_path, formatted) == (0, "True False\nTrue False\n", "")


def test_none_annotation_is_only_spelling(tmp_path: Path):
    """Adding a void annotation changes no Rust, and formatting preserves the spelling."""
    code = RULES + """class Changed(Exception):
    pass


class Counter:
    n: int

    def clear(mutable self) -> None:
        self.n = 0


def stop_now() -> None raise Changed:
    raise Changed()


async def hello() -> None:
    print("hi")


def main() -> None:
    r = Result()
    apply(r, adder(3))
    print(r.score)
"""
    path = tmp_path / "main.crn"
    outputs = []
    for text in (code, code.replace(" -> None", "")):
        path.write_text(text, encoding="utf8")
        outputs.append(to_rust(path))
        subprocess.run(
            [sys.executable, "-m", "carnelian", "format", path.name], cwd=tmp_path, check=True
        )
        assert path.read_text(encoding="utf8").count(" -> None") == text.count(" -> None")
    assert outputs[0] == outputs[1]
    refused(
        tmp_path,
        "def main():\n    def inner() -> None:\n        return 3\n    inner()\n",
        "gives nothing",
    )
