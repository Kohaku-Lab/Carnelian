"""A closure needs the same binding only on paths where it survives."""

from pathlib import Path

import pytest
from test_run import run

BRANCHES = """class Missing(Exception):
    pass


def choose(op: str, text: str) -> (() -> int) raise Missing:
    match op:
        case "first":
            target = int(text) or raise Missing()
            def first() -> int:
                return target
            return first
        case "second":
            target = int(text) or raise Missing()
            return lambda: target + 1
        case _:
            raise Missing()


def select(flag: bool) -> () -> int:
    n = 1
    if flag:
        return lambda: n
    n = 2
    def other() -> int:
        return n
    return other


def read(text: str) -> () -> int:
    try:
        n = int(text)
        return lambda: n
    except ParseError:
        n = 42
        return lambda: n


def keep(flag: bool, mutable fs: list[() -> int]) raise Missing:
    n = 9
    if flag:
        fs.append(lambda: n)
        raise Missing()
    n = 10
    fs.append(lambda: n)


def main():
    a = choose("first", "2") or stop
    b = choose("second", "2") or stop
    print(a(), b(), select(True)(), select(False)(), read("7")(), read("x")())
    fs: list[() -> int] = []
    try:
        keep(True, fs)
    except Missing:
        pass
    keep(False, fs) or stop
    print([f() for f in fs])
"""


def test_unreachable_assignments(tmp_path: Path):
    """An assignment in another case or behind a return or raise is not a later write."""
    assert run(tmp_path, BRANCHES) == (0, "2 3 1 2 7 42\n[9, 10]\n", "")


def test_called_locally(tmp_path: Path):
    """Local calls see the latest value. A short-lived alias ends before the next turn."""
    text = """def main():
    n = 0
    for i in range(3):
        n = i
        def read() -> int:
            return n
        f = lambda: n
        alias = f
        print(read(), alias())
        n += 1
        print(read())
"""
    assert run(tmp_path, text) == (0, "0 0\n1\n1 1\n2\n2 2\n3\n", "")


def test_only_this_turn(tmp_path: Path):
    """A list made and used inside the loop and a synchronous helper only see this turn."""
    text = """def call(f: () -> int) -> int:
    return f()


def main():
    n = 0
    for i in range(3):
        n = i
        def read() -> int:
            return n
        fs: list[() -> int] = [lambda: n]
        gs: list[() -> int] = []
        gs.append(lambda: n)
        print(call(read), fs[0](), gs[0]())
"""
    assert run(tmp_path, text) == (0, "0 0 0\n1 1 1\n2 2 2\n", "")


def test_finally_on_the_return_path(tmp_path: Path):
    """A finally clause runs before a return, but a statement past that clause does not."""
    text = """def make(flag: bool) -> () -> int:
    n = 1
    try:
        if flag:
            return lambda: n
    finally:
        print(3)
    n = 2
    return lambda: n


def main():
    print(make(True)(), make(False)())
"""
    assert run(tmp_path, text) == (0, "3\n3\n1 2\n", "")
    changed = text.replace("print(3)", "n = 3")
    status, _, error = run(tmp_path, changed)
    assert status == 1 and "`n`, assigned again on line 7" in error, error


def test_loop_exits_before_restarting(tmp_path: Path):
    """No back edge after break; a saved name is fresh even when an outer name changes."""
    text = """def main():
    n = 0
    fs: list[() -> int] = []
    for i in range(3):
        n = i
        saved_n = n
        fs.append(lambda: saved_n)
        if i == 1:
            fs.append(lambda: n)
            break
    print([f() for f in fs])
"""
    assert run(tmp_path, text) == (0, "[0, 1, 1]\n", "")


@pytest.mark.parametrize(
    "body,line",
    [
        ("n = 0\nfor i in range(3):\n    n = i\n    fs.append(lambda: n)", 5),
        ("for i in range(3):\n    n = i * 2\n    fs.append(lambda: n)\n    n += 1", 6),
        ("n = 2\nfs.append(lambda: n)\nif n > 0:\n    n = 3", 6),
        ("n = 2\ndef read() -> int:\n    return n\nfs.append(read)\nn = 3", 7),
        (
            "for i in range(2):\n    n = i\n    for j in range(2):\n"
            "        n = j\n        fs.append(lambda: n)",
            6,
        ),
        ("n = 1\ntry:\n    fs.append(lambda: n)\n    int('x')\nexcept ParseError:\n    n = 2", 8),
    ],
)
def test_reachable_write(tmp_path: Path, body: str, line: int):
    """A write in the next turn counts, but only for a binding carried across that edge."""
    source = "def main():\n    fs: list[() -> int] = []\n    " + body.replace("\n", "\n    ")
    status, out, error = run(tmp_path, source + "\n    print([f() for f in fs])\n")
    assert status == 1 and out == "", error
    assert f"`n`, assigned again on line {line}" in error, error
    assert "saved_n = n" in error


def test_returned_after_rebinding(tmp_path: Path):
    """A direct call can read a new value, but a returned function cannot carry a stale one."""
    source = """def make() -> () -> int:
    n = 1
    def read() -> int:
        return n
    n = 3
    return read


def main():
    print(make()())
"""
    status, _, error = run(tmp_path, source)
    assert status == 1 and "`n`, assigned again on line 5" in error, error


NESTED = """class Holder:
    read: () -> int


def keep(mutable fs: list[() -> int], f: () -> int):
    fs.append(f)


def main():
    n = 1
    fs: list[() -> int] = []
"""


@pytest.mark.parametrize(
    "make",
    [
        "def mid() -> () -> int:\n    return lambda: n\nfs.append(mid())",
        "def mid() -> () -> int:\n    def read() -> int:\n        return n\n    return read\n"
        "fs.append(mid())",
        "def mid():\n    fs.append(lambda: n)\nmid()",
        "def mid() -> Holder:\n    return Holder(lambda: n)\nh = mid()\nfs.append(h.read)",
        'def mid() -> dict[str, () -> int]:\n    return {"x": lambda: n}\nfs.append(mid()["x"])',
        "def mid() -> yield () -> int:\n    yield lambda: n\n"
        "for item in mid():\n    fs.append(item)",
        "def mid():\n    keep(fs, lambda: n)\nmid()",
        "def a():\n    def b():\n        def c():\n            fs.append(lambda: n)\n"
        "        c()\n    b()\na()",
        "gs: list[() -> None] = [lambda: fs.append(lambda: n)]\ngs[0]()\ngs = []",
    ],
)
def test_kept_after_the_maker_returns(tmp_path: Path, make: str):
    """Even after the maker itself dies, a surviving result can still see its outer binding."""
    text = NESTED + "    " + make.replace("\n", "\n    ") + "\n"
    line = text.count("\n") + 1
    status, _, error = run(tmp_path, text + "    n = 2\n    print(fs[0]())\n")
    assert status == 1 and f"`n`, assigned again on line {line}" in error, error


def test_maker_uses_the_binding_at_its_call(tmp_path: Path):
    """An assignment before the call matters to the maker but not to its future result."""
    text = NESTED + """    def outer() -> () -> int:
        def mid() -> () -> int:
            return lambda: n
        return mid()
    n = 2
    fs.append(outer())
    print(fs[0]())
"""
    assert run(tmp_path, text) == (0, "2\n", "")
    changed = text.replace("    print(fs", "    n = 3\n    print(fs")
    status, _, error = run(tmp_path, changed)
    assert status == 1 and "`n`, assigned again" in error, error


def test_fresh_binding_through_a_factory(tmp_path: Path):
    """A factory makes no difference to the binding's lifetime across a loop edge."""
    text = NESTED.replace("    n = 1\n", "") + """    for i in range(3):
        n = i
        def make() -> () -> int:
            return lambda: n
        fs.append(make())
    print([f() for f in fs])
"""
    assert run(tmp_path, text) == (0, "[0, 1, 2]\n", "")
    for changed in (
        text.replace("    for i", "    n = 0\n    for i"),
        text.replace("        fs.append(make())", "        fs.append(make())\n        n += 1"),
    ):
        status, _, error = run(tmp_path, changed)
        assert status == 1 and "`n`, assigned again" in error, error
