"""Classes with an `__init__` and the methods that Python calls by itself, used from Python."""

import ast
import copy
import subprocess
import sys
from pathlib import Path
from types import ModuleType

import pytest
from crates import build_extension, to_rust

SHELVES = Path(__file__).resolve().parents[1] / "corpus" / "python" / "shelves"


@pytest.fixture(scope="module")
def shelves() -> ModuleType:
    return build_extension("shelves", to_rust(SHELVES / "main.crn"))


def test_init_makes_an_object(shelves: ModuleType):
    words = ["a", "b"]
    shelf = shelves.Shelf(" top ", words)
    words.append("c")

    assert (shelf.label, list(shelf.words), shelf.closed) == ("top", ["a", "b"], 0)
    assert shelves.Shelf(label="x").words == []
    with pytest.raises(shelves.Wrong, match="too many words"):
        shelves.Shelf("x", ["a", "b"], limit=1)


def test_a_trait_gives_methods(shelves: ModuleType):
    assert shelves.Shelf("top").title() == "TOP"


def test_an_object_is_like_a_list(shelves: ModuleType):
    shelf = shelves.Shelf("top", ["a", "b"])
    shelf.add("a")
    shelf[1] = "z"

    assert len(shelf) == 2 and "z" in shelf and "b" not in shelf
    assert (shelf[0], shelf[-1], list(shelf), str(shelf)) == ("a", "z", ["a", "z"], "a, z")
    with pytest.raises(RuntimeError, match="there is no item 7"):
        shelf[7]


def test_with_gives_the_object_itself(shelves: ModuleType):
    shelf = shelves.Shelf("top")
    with shelf as inside:
        assert inside is shelf
        inside.add("x")
    assert (shelf.closed, len(shelf)) == (1, 1)

    with pytest.raises(KeyError), shelf:
        raise KeyError
    assert shelf.closed == 2


def test_operators(shelves: ModuleType):
    one, two = shelves.Money(150), shelves.Money(50)

    assert one + two == shelves.Money(200) and one != two
    assert two <= one and one >= two and not one <= two
    assert two < one and one > two and not one < two
    assert (repr(one * 2), repr(-one), str(two)) == ("3.00 EUR", "-1.50 EUR", "0.50 EUR")
    assert (bool(one), bool(shelves.Money(0)), one(), one(times=3)) == (True, False, 300, 450)
    assert shelves.total([one, two, one]) == shelves.Money(350)
    assert copy.copy(one) == one
    with pytest.raises(TypeError):
        one + 1


def test_the_stub_says_the_same():
    run = [sys.executable, "-m", "carnelian", "stubs", SHELVES / "main.crn"]
    text = subprocess.run(run, check=True, capture_output=True, encoding="utf-8").stdout

    ast.parse(text)
    assert (
        "def __new__(cls, label: str, words: Sequence[str] = [], limit: int = 5) -> Shelf" in text
    )
    assert "def __iter__(self) -> Iterator[str]: ..." in text
    assert "def __add__(self, other: Money) -> Money: ..." in text


def test_an_object_is_a_key(shelves: ModuleType):
    spot = shelves.Spot
    assert hash(spot(1, 2)) == hash((1, 2)) and spot(1, 2) in {spot(1, 2)}

    counts = shelves.counted([spot(1, 2), spot(3, 4), spot(1, 2)])
    assert counts == {spot(1, 2): 2, spot(3, 4): 1}
    assert shelves.highest(counts, {spot(3, 4)}) == 1
