"""Every type goes to Python and comes back, alone and in every other one."""

import tempfile
from pathlib import Path
from random import Random
from types import ModuleType

import pytest
from crates import build_extension, to_rust

HEAD = """
export Spot, Color, {names} to python

enum Color:
    Red
    Mixed(parts: int)

class Spot:
    x: int
    name: str = "here"
"""

ONE = """
def same_{at}(value: {type}) -> {type}:
    return value

def copy_{at}(value: {type}) -> {type}:
    return clone(value)

def first_{at}(values: list[{type}]) -> {type}:
    return clone(values[0])

class Holds{at}:
    value: {type}
"""

# How a value of each type is written in Python.
ALONE = {
    "int": "-3",
    "float": "2.5",
    "bool": "True",
    "str": "'a 名'",
    "bytes": "b'\\x00\\xff'",
    "Color": "made.Color.Mixed(4)",
    "Spot": "made.Spot(1, 'b')",
}
KEYS = ["int", "bool", "str", "Color"]
# These are only ways to keep a number. Alone they are an `int` and a `float`.
SMALL = {"i32": "-255", "f32": "0.5"}
AROUND = {
    "list[{}]": "[{0}, {0}]",
    "dict[str, {}]": "{{'b': {0}, 'a': {0}}}",
    "tuple[{}, int]": "({0}, 7)",
    "{} | None": "{0}",
}


def types() -> dict[str, str]:
    """Types with a value of each: alone, in each other one, and some that are deeper."""
    all = dict(ALONE)
    for key in KEYS:
        all[f"set[{key}]"] = f"{{{ALONE[key]}}}"
        all[f"dict[{key}, int]"] = f"{{{ALONE[key]}: 1}}"

    def around(some: list[str]):
        for inner in some:
            for outer, value in AROUND.items():
                if not (inner.endswith("| None") and outer.endswith("| None")):
                    all[outer.format(inner)] = value.format(all[inner])

    for small, value in SMALL.items():
        all[f"list[{small}]"] = f"[{value}]"
        all[f"dict[str, {small}]"] = f"{{'a': {value}}}"

    around(list(all))
    around(Random(7).sample(sorted(all), 25))
    return all


TYPES = types()


@pytest.fixture(scope="module")
def made() -> ModuleType:
    """The module with functions and a class for each type."""
    kinds = ["same_{}", "copy_{}", "first_{}", "Holds{}"]
    names = ", ".join(kind.format(at) for at in range(len(TYPES)) for kind in kinds)
    parts = [ONE.format(at=at, type=type) for at, type in enumerate(TYPES)]

    with tempfile.TemporaryDirectory() as folder:
        source = Path(folder) / "every_type.crn"
        source.write_text(HEAD.format(names=names) + "".join(parts), encoding="utf-8")
        return build_extension("every_type", to_rust(source))


@pytest.mark.parametrize("at", range(len(TYPES)), ids=list(TYPES))
def test_a_type_goes_both_ways(made: ModuleType, at: int):
    value = eval(list(TYPES.values())[at])
    results = [
        getattr(made, f"same_{at}")(value),
        getattr(made, f"copy_{at}")(value),
        getattr(made, f"first_{at}")([value]),
        getattr(made, f"Holds{at}")(value).value,
    ]
    for result in results:
        assert result == value
        assert isinstance(result, type(value))

    # The order of a dict comes along.
    if isinstance(value, dict):
        assert [list(result) for result in results] == [list(value)] * 4


def test_none_goes_both_ways(made: ModuleType):
    for at, type in enumerate(TYPES):
        if type.endswith("| None"):
            assert getattr(made, f"copy_{at}")(None) is None
            assert getattr(made, f"Holds{at}")(None).value is None
