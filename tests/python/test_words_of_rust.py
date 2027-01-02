"""A file may have a word of Rust as its name, as may everything in it."""

import os
import subprocess
import sys
from pathlib import Path

import pytest

MODES = pytest.mark.parametrize("plain", ["", "all"])

TOOLS = """
class Low(Exception):
    n: int


class High(Exception):
    n: int


enum Way:
    left
    right(n: int)


LIMIT = 4


def final(f: (int) -> int raise Low) -> ((int) -> int raise Low):
    def wrapped(x: int) -> int raise Low:
        return (f(x) or raise) + 10

    return wrapped


def box(f: ((int) -> int raise Low, High)) -> ((int) -> int raise Low, High):
    def wrapped(x: int) -> int raise Low, High:
        return (f(x) or raise) * 2

    return wrapped


def parsed(f: (str) -> int raise ParseError) -> ((str) -> int raise ParseError):
    def wrapped(text: str) -> int raise ParseError:
        return (f(text) or raise) + 100

    return wrapped


def read(text: str) -> int raise ParseError, Low:
    n = int(text) or raise
    if n < 0:
        raise Low(n)
    return n


def numbers(text: str) -> yield int raise ParseError:
    for part in text.split(","):
        yield int(part) or raise


def apply(f: (int) -> int raise Low, n: int) -> int raise Low:
    return f(n) or raise


def turn(way: Way) -> Way:
    return match way:
        case Way.left: Way.right(LIMIT)
        case Way.right(n): Way.left
"""

MAIN = """
from .match import LIMIT, High, Low, Way, apply, box, final, numbers, parsed, read, turn


@final
def one(x: int) -> int raise Low:
    if x < 0:
        raise Low(x)
    return x


@box
def two(x: int) -> int raise Low, High:
    if x < 0:
        raise Low(x)
    if x > LIMIT:
        raise High(x)
    return x


@parsed
def three(text: str) -> int raise ParseError:
    return int(text) or raise


def both(text: str) -> int raise ParseError, Low, High:
    return (read(text) or raise) + (two(3) or raise)


def main():
    for n in [1, -1, 9]:
        try:
            print(one(n), apply(one, n), two(n))
        except Low as low:
            print("low", low.n)
        except High as high:
            print("high", high.n)
    for text in ["4", "x", "-3"]:
        try:
            print(three(text), both(text))
        except ParseError as error:
            print(error)
        except Low as low:
            print("low", low.n)
        except High as high:
            print("high", high.n)
    try:
        for n in numbers("1,x") or raise:
            print(n)
    except ParseError as error:
        print(error)
    print(turn(Way.left), turn(Way.right(2)))
"""

PRINTED = [
    *["11 11 2", "low -1", "high 9", "104 10", '"x" is no int', "low -3"],
    *["1", '"x" is no int', "Way.right(n=4) Way.left"],
]

SHOP = """
export Item, Empty, Kind, first to python

LIMIT = 3


class Item:
    type: str
    move: int = 1


class Empty(Exception):
    where: str


enum Kind:
    small
    large(ref: int)


def first(items: list[Item]) -> Item raise Empty:
    if not items:
        raise Empty("first")
    return items[0]
"""

USE = """
from .type import LIMIT, Empty, Item, Kind, first

export kind, moved, loop to python


def kind(item: Item) -> Kind:
    if item.move > LIMIT:
        return Kind.large(item.move)
    return Kind.small


def moved(items: list[Item], given: Item | None) -> Item raise Empty:
    box = first(items) or raise
    return given or box


def loop(dyn: int) -> list[int]:
    return [dyn + impl for impl in range(2)]
"""

ASKED = """
import carnelian

carnelian.allow_imports()
import use
from type import Empty, Item, Kind

item = Item("a", 5)
print(use.kind(item), use.kind(Item("b")), use.loop(3), use.loop(dyn=1))
print(use.moved([item], None).type, use.moved([item], Item("c")).type)
try:
    use.moved([], None)
except Empty as error:
    print(type(error).__name__, error.where)
"""


def ran(command: list[str], folder: Path, plain: str) -> list[str]:
    """What a command prints. The Rust that it builds has no warnings."""
    environment = {**os.environ, "CARNELIAN_PLAIN": plain, "RUSTFLAGS": "-Dwarnings"}
    one = subprocess.run(
        command, cwd=folder, capture_output=True, encoding="utf-8", env=environment, check=False
    )
    assert one.returncode == 0, one.stderr
    return one.stdout.splitlines()


@MODES
def test_errors_constants_and_decorators_come_from_such_a_file(tmp_path: Path, plain: str):
    """Each way in which one file says the path of another."""
    (tmp_path / "match.crn").write_text(TOOLS, encoding="utf-8")
    (tmp_path / "main.crn").write_text(MAIN, encoding="utf-8")
    assert ran([sys.executable, "-m", "carnelian", "run", "main.crn"], tmp_path, plain) == PRINTED


@MODES
def test_python_imports_such_a_file(tmp_path: Path, plain: str):
    """Classes, errors and enums cross between two files that Python imports."""
    (tmp_path / "type.crn").write_text(SHOP, encoding="utf-8")
    (tmp_path / "use.crn").write_text(USE, encoding="utf-8")
    (tmp_path / "ask.py").write_text(ASKED, encoding="utf-8")
    lines = ran([sys.executable, "ask.py"], tmp_path, plain)
    assert lines == ["Kind.large(ref=5) Kind.small [3, 4] [1, 2]", "a c", "Empty first"]
