"""Values that stand too deep inside of each other give a `RecursionError`, and end no process."""

import subprocess
import sys
import tempfile
from collections.abc import Iterator
from pathlib import Path

import pytest

SHAPES = """
export Shape, deep to python

enum Shape:
    Both(left: Shape, right: Shape)
    Row(all: own list[Shape])
    Empty

def deep(count: int) -> Shape:
    made = Shape.Empty
    for _ in range(count):
        made = Shape.Both(made, Shape.Empty)
    return made
"""
DEEP = """
from .shapes import Shape

export Chain, One, Other, Around, Node, Keeper to python
export chain, others, around, nodes, put, count to python

enum Chain:
    More(value: int, rest: Chain)
    End

enum One:
    Has(all: own list[Other])
    Stop

enum Other:
    Has(one: int | One)
    By(all: own dict[str, One])

enum Around:
    Only(shape: Shape)

class Node:
    value: int
    next: Node | None

class Keeper:
    shape: Shape

def chain(count: int) -> Chain:
    made = Chain.End
    for at in range(count):
        made = Chain.More(at, made)
    return made

def others(count: int) -> One:
    made = One.Stop
    for at in range(count):
        made = One.Has([Other.Has(made)]) if at % 2 == 0 else One.Has([Other.By({"a": made})])
    return made

def around(count: int) -> Around:
    made = Shape.Empty
    for _ in range(count):
        made = Shape.Row([made])
    return Around.Only(made)

def nodes(count: int) -> Node | None:
    made: Node | None = None
    for at in range(count):
        made = Node(at, made)
    return made

def put(mutable keeper: Keeper, count: int):
    made = Shape.Empty
    for _ in range(count):
        made = Shape.Both(made, Shape.Empty)
    keeper.shape = made

def count(shape: Shape) -> int:
    match shape:
        case Shape.Both(left, _):
            return 1 + count(left)
        case _:
            return 1
"""
START = """
import copy
import pickle
import threading

import carnelian

carnelian.allow_imports()

from shop.deep import *
from shop.shapes import *


def refused(do):
    try:
        do()
    except RecursionError:
        return True
    return False
"""


@pytest.fixture
def folder() -> Iterator[Path]:
    """A folder with the modules."""
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder).resolve()
        (root / "shop").mkdir()
        (root / "shop" / "__init__.py").touch()
        (root / "shop" / "shapes.crn").write_text(SHAPES.lstrip(), encoding="utf-8")
        (root / "shop" / "deep.crn").write_text(DEEP.lstrip(), encoding="utf-8")
        yield root


def runs(folder: Path, program: str) -> None:
    """Runs a program of Python, which ends well."""
    (folder / "main.py").write_text(START + program + '\nprint("ended")\n', encoding="utf-8")
    command = [sys.executable, "main.py"]
    ran = subprocess.run(command, cwd=folder, capture_output=True, text=True, encoding="utf-8")
    assert (ran.returncode, ran.stdout) == (0, "ended\n"), ran.stdout + ran.stderr


ENUMS = """
def built(count):
    made = Shape.Empty
    for _ in range(count):
        made = Shape.Both(made, Shape.Empty)
    return made


def work():
    # As deep as it may be, everything works.
    for make in [deep, chain, built]:
        one, other = make(999), make(999)
        assert one == other and one != make(998)
        assert copy.copy(one) == copy.deepcopy(one) == one
        # Python 3.11 counts a `repr` with its own calls, so it gets less deep.
        short = make(300)
        assert repr(short) == str(short) and len(repr(short)) > 2990
    assert hash(chain(999)) == hash(chain(999))
    assert count(deep(999)) == 1000
    assert others(499) == others(499) and around(998) == around(998)

    # One more is too deep, and so is much more.
    for more in [1000, 3000, 9000]:
        for make in [deep, chain, built]:
            assert refused(lambda: make(more)), (make, more)
    for more in [500, 3000]:
        assert refused(lambda: others(more)), more
    for more in [999, 3000]:
        assert refused(lambda: around(more)), more

    # Neither can it be made of two that are not.
    assert refused(lambda: Shape.Both(deep(999), Shape.Empty))
    assert refused(lambda: Shape.Row([Shape.Empty, deep(999)]))
    assert Shape.Row([deep(998)]) == Shape.Row([deep(998)])

    # It can stand in an object, where Python does not get it.
    keeper = Keeper(deep(3))
    for more in [1000, 9000]:
        put(keeper, more)
        for do in [lambda: keeper.shape, lambda: repr(keeper), lambda: pickle.dumps(keeper)]:
            assert refused(do)
    put(keeper, 999)
    assert keeper == copy.deepcopy(keeper) and keeper.shape == deep(999)


work()
thread = threading.Thread(target=work)
thread.start()
thread.join()
"""


def test_deep_enums(folder: Path):
    """Python has no value of an enum that is deeper than it can copy, compare, show and free."""
    runs(folder, ENUMS)


OBJECTS = """
assert repr(nodes(300)).count("Node(") == 300
for more in [1001, 9000, 40_000]:
    node = nodes(more)
    assert refused(lambda: repr(node)), more
    assert node.next.value == more - 2
# It counts how deep they are at a time, and not how many.
assert repr([nodes(300)] * 9).count("Node(") == 300 * 9
"""


def test_deep_objects_as_text(folder: Path):
    """A chain of objects may be as long as it likes, and the text of it may not."""
    runs(folder, OBJECTS)


PICKLES = """
for one in [deep(100), chain(100), others(50), around(100), nodes(100)]:
    assert pickle.loads(pickle.dumps(one)) == one
for more in [3000, 40_000]:
    node = nodes(more)
    assert refused(lambda: pickle.dumps(node)), more
"""


def test_deep_values_through_pickle(folder: Path):
    """What is not deep goes through `pickle`, and what is very deep is refused."""
    runs(folder, PICKLES)
