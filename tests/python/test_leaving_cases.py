"""A case of a `match` with a value may leave, and a call that never comes back ends its block."""

import os
import subprocess
import sys
from pathlib import Path

import pytest

LEAVES = {
    "raise": "raise ValueError(f'no {name}')",
    "return": "return -1",
    "continue": "continue",
    "break": "break",
}
NAMES = [["s", "m", "s"], ["m", "x", "s"], ["x"], []]
MODES = pytest.mark.parametrize("plain", ["", "all"])


def run(path: Path, plain: str) -> tuple[str, int]:
    """What a program prints, and how it ends. Its Rust has no warnings."""
    command = [sys.executable, "-m", "carnelian", "run", str(path)]
    environment = {**os.environ, "CARNELIAN_PLAIN": plain, "RUSTFLAGS": "-Dwarnings"}
    ran = subprocess.run(
        command, capture_output=True, encoding="utf-8", env=environment, check=False
    )
    assert "rust:" not in ran.stderr, ran.stderr
    return ran.stdout, ran.returncode


def sizes(names: list[str], leave: str) -> int | str:
    """What the program below works out, in Python."""
    total = 0
    for name in names:
        if name in ("s", "m"):
            total += {"s": 1, "m": 2}[name]
        elif leave == "raise":
            return f"no {name}"
        elif leave == "return":
            return -1
        elif leave == "break":
            break
    return total


def function(name: str, leave: str, first: bool, below: bool, typed: bool) -> str:
    """A loop over names, in which one case of a `match` leaves."""
    space = "\n                " if below else " "
    away = f"            case 'x':{space}{LEAVES[leave]}\n"
    last = f"            case _:{space}{LEAVES[leave]}\n"
    gives = f"            case 's':{space}1\n            case 'm':{space}2\n"
    other = f"            case 's':{space}1\n            case _:{space}2\n"
    raises = " raise ValueError" if leave == "raise" else ""
    return (
        f"def {name}(names: list[str]) -> int{raises}:\n"
        "    total = 0\n    for name in names:\n"
        f"        n{': int' if typed else ''} = match name:\n"
        f"{away + other if first else gives + last}"
        "        total += n\n    return total\n"
    )


@MODES
def test_a_case_leaves_from_where_it_stands(tmp_path: Path, plain: str):
    """Each way, as the first and as the last case, behind the case and below it."""
    parts, calls, expected = [], [], []
    for leave in LEAVES:
        for which in range(8):
            name = f"{leave}_{which}"
            parts.append(function(name, leave, *(bool(which >> at & 1) for at in range(3))))
            for names in NAMES:
                line = f"print({name}({names}))"
                if leave == "raise":
                    line = f"try:\n        {line}\n    except ValueError as e:\n        print(e)"
                calls.append(f"    {line}\n")
                expected.append(str(sizes(names, leave)))

    path = tmp_path / "main.crn"
    path.write_text("\n\n".join([*parts, "def main():\n" + "".join(calls)]), encoding="utf-8")
    output, code = run(path, plain)
    assert (output.splitlines(), code) == (expected, 0)


WAYS_OUT = """
def returned(n: int) -> int:
    return match n:
        case 1: 10
        case _: LEAVE(n)


def text_of(n: int) -> str:
    if n > 0:
        text = "a"
    else:
        LEAVE(n)
    return text


def known(n: int | None) -> int:
    if n is None:
        LEAVE(4)
    return n + 1


def checked(n: int) -> int raise ValueError:
    if n == 0:
        raise ValueError("zero")
    if n > 0:
        return n
    LEAVE(5)


def read(text: str) -> int:
    try:
        n = int(text)
    except ValueError:
        LEAVE(6)
    return n


class Box:
    size: int

    def __init__(self, size: int):
        if size > 0:
            self.size = size
        else:
            LEAVE(7)


def call(act: (int) -> None):
    act(8)


def closes():
    try:
        LEAVE(9)
    finally:
        print("not printed")


async def waits(n: int) -> int:
    if n > 0:
        return n
    LEAVE(10)


async def main():
    print(returned(1), text_of(1), known(1), checked(1) or stop, read("1"), Box(1).size)
    print(await waits(1))
    LAST
    print("not printed")
"""
LAST = {
    "returned": ("print(returned(3))", 3),
    "branch": ("print(text_of(0))", 0),
    "present": ("print(known(None))", 4),
    "raising": ("print(checked(-1) or stop)", 5),
    "handler": ("print(read('x'))", 6),
    "constructor": ("print(Box(0).size)", 7),
    "value": ("call(LEAVE)", 8),
    "lambda": ("call(lambda n: LEAVE(n))", 8),
    "finally": ("closes()", 9),
    "async": ("print(await waits(0))", 10),
}


@MODES
@pytest.mark.parametrize("last", LAST)
def test_exit_now_ends_what_it_stands_in(tmp_path: Path, last: str, plain: str):
    """No value is missing behind it, and nothing below it runs."""
    line, code = LAST[last]
    source = "from std.env import exit_now\n\n" + WAYS_OUT.replace("LAST", line)
    path = tmp_path / "main.crn"
    path.write_text(source.replace("LEAVE", "exit_now"), encoding="utf-8")
    assert run(path, plain) == ("10 a 2 1 1 1\n1\n", code)


@MODES
def test_what_rust_says_never_comes_back_ends_a_block(tmp_path: Path, plain: str):
    """`-> !` of a function in a crate is enough."""
    source = "from rust.std.process import exit\n\n" + WAYS_OUT.replace("LAST", LAST["handler"][0])
    path = tmp_path / "main.crn"
    path.write_text(source.replace("LEAVE", "exit"), encoding="utf-8")
    assert run(path, plain) == ("10 a 2 1 1 1\n1\n", 6)
