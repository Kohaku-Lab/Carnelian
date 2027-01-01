"""Enums, tuples, sets, bytes and small numbers, and types of several files, used from Python."""

import copy
import tempfile
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import pytest
from crates import build_extension, to_rust

VALUES = Path(__file__).resolve().parents[1] / "corpus" / "python" / "values" / "main.crn"


@pytest.fixture(scope="module")
def values() -> ModuleType:
    return build_extension("values", to_rust(VALUES))


def refused(call: Callable[[], object], error: type[Exception]) -> str:
    """What the error of a call says."""
    with pytest.raises(error) as raised:
        call()
    return str(raised.value)


def test_a_variant_is_a_class_of_its_enum(values: ModuleType):
    shape = values.Shape
    circle = shape.Circle(2)

    assert isinstance(circle, shape.Circle) and isinstance(circle, shape)
    assert not isinstance(circle, shape.Path)
    assert (circle.radius, circle.area()) == (2.0, 12.0)
    assert shape.Path([(1, 2)]).name == "way"
    assert shape.Circle.__qualname__ == "Shape.Circle" and shape.__module__ == "values"
    assert shape.__doc__ == "A figure, or none."

    # One that holds nothing is a value.
    assert isinstance(shape.Empty, shape)
    assert values.next_to(shape.Circle(1)).first == shape.Circle(1)
    refused(lambda: shape(), TypeError)
    refused(lambda: setattr(circle, "radius", 3.0), AttributeError)


def test_python_can_match_an_enum(values: ModuleType):
    shape = values.Shape

    def said(one: object) -> str:
        match one:
            case shape.Circle(r) if r > 1:
                return "large"
            case shape.Circle(radius=r):
                return f"{r}"
            case shape.Path(points=[(x, _), *_]):
                return f"from {x}"
            case shape.Empty:
                return "empty"
        return "other"

    shapes = [shape.Circle(2), shape.Circle(1), shape.Path([(7, 1)]), shape.Empty]
    assert [said(one) for one in shapes] == ["large", "1.0", "from 7", "empty"]
    assert said(shape.Group(shape.Empty, set())) == "other"


def test_enums_are_compared_shown_hashed_and_copied(values: ModuleType):
    shape, color = values.Shape, values.Color
    group = shape.Group(shape.Empty, {"a"})

    assert repr(group) == "Shape.Group(first=Shape.Empty, tags={'a'})"
    assert (group == shape.Group(shape.Empty, {"a"}), group == shape.Empty) == (True, False)
    assert copy.copy(group) == copy.deepcopy(group) == group
    assert values.count({color.Red: 3, color.Green: 1}, {(1, 2): "a"}) == 4
    assert {color.Red, color.Red, color.Green} == {color.Green, color.Red}
    refused(lambda: hash(group), TypeError)

    assert values.next_to(shape.Empty) == shape.Circle(1.0)
    assert values.next_to(shape.Empty, color.Red) == shape.Path([(0, 0)], "way")
    assert values.known([shape.Empty, group], shape.Empty) == [True, False]
    assert values.next_to(shape.Empty, color.Red, at=(4, 5)).points == [(4, 5)]


def test_tuples_go_both_ways(values: ModuleType):
    given = values.mirrored((1, "a"), ([1, 2], True))
    assert given == ("a", 1, [1]) and isinstance(given, tuple)

    refused(lambda: values.mirrored((1,), ([1], True)), ValueError)
    refused(lambda: values.mirrored([1, "a"], ([1], True)), TypeError)
    assert values.Paper((1, 2)).size == (1, 2.0)


def test_sets_go_both_ways(values: ModuleType):
    assert values.in_both({1, 2, 3}, frozenset({2, 3, 4})) == {2, 3}
    assert values.in_both({1}, {"a": 1}.keys() & set()) == set()
    assert values.groups(["Tea", "tea"]) == {"tea": {"Tea", "tea"}}
    refused(lambda: values.in_both([1], {1}), TypeError)
    refused(lambda: values.in_both({"a"}, {1}), TypeError)

    known = {"a"}
    same = known
    values.learn(known, {"b"}, first="c")
    assert same == {"a", "b", "c"}


def test_a_set_of_an_object_is_a_copy(values: ModuleType):
    paper = values.Paper((1, 2.0), {values.Color.Red})

    said = refused(lambda: paper.colors.add(values.Color.Green), TypeError)
    assert "this set is a copy" in said
    refused(lambda: values.learn(paper.colors, set()), TypeError)
    refused(lambda: paper.drawn.append(values.Shape.Empty), TypeError)

    paper.colors = paper.colors | {values.Color.Green}
    assert paper.colors == {values.Color.Red, values.Color.Green}
    assert repr(values.Paper((1, 2))) == (
        "Paper(size=(1, 2.0), colors=set(), drawn=[], ink=Color.Red, raw=b'\\x00', copies=1)"
    )


def test_bytes_and_small_numbers(values: ModuleType):
    assert values.reversed_bytes(b"abcd") == b"dcb"
    assert values.reversed_bytes(bytearray(b"ab"), limit=1) == b"b"
    assert values.Paper((1, 2), raw=b"xy").raw == b"xy"
    refused(lambda: values.reversed_bytes("abc"), TypeError)

    assert values.larger(200, by=3) == 600
    refused(lambda: values.larger(256), OverflowError)
    refused(lambda: values.larger(255, by=1000), RuntimeError)
    refused(lambda: values.larger(1, by=-1), RuntimeError)
    assert values.Paper((1, 2), copies=9).copies == 9


SHOP = """
export Item, Kind, Gone, renamed to python


class Item:
    name: str
    tags: list[str] = []

enum Kind:
    New
    Used(years: int)

class Gone(Exception):
    name: str

def renamed(mutable item: Item, name: str):
    item.name = name

def find(items: list[Item], name: str) -> Item raise Gone:
    for item in items:
        if item.name == name:
            return clone(item)
    raise Gone(name)
"""

MAIN = """
from .shop import Item, Kind, Gone as Missing, find, renamed

export Closed, Shelf, pick, used to python


class Closed(Exception):
    pass

class Shelf:
    items: list[Item] = []
    kind: Kind = Kind.New

def pick(shelf: Shelf, name: str) -> Item raise Missing, Closed:
    if len(shelf.items) == 0:
        raise Closed("nothing here")
    return find(shelf.items, name) or raise

def used(item: Item, mutable other: Item) -> dict[str, Kind]:
    renamed(other, item.name + "!")
    return {item.name: Kind.Used(len(item.tags))}
"""


def test_types_of_another_file_are_the_same_class():
    folder = Path(tempfile.mkdtemp())
    (folder / "shop.crn").write_text(SHOP, encoding="utf-8")
    (folder / "main.crn").write_text(MAIN, encoding="utf-8")
    shop, main = to_rust(folder / "shop.crn"), to_rust(folder / "main.crn")
    near = build_extension("near", main, shop=shop)

    tea = near.Item("tea", ["hot"])
    shelf = near.Shelf([tea], near.Kind.Used(2))
    assert near.pick(shelf, "tea") == tea
    assert shelf.kind == near.Kind.Used(2) and near.Shelf().kind == near.Kind.New

    with pytest.raises(near.Gone) as raised:
        near.pick(shelf, "cup")
    assert raised.value.name == "cup"
    refused(lambda: near.pick(near.Shelf(), "tea"), near.Closed)

    cup = near.Item("cup")
    assert near.used(tea, cup) == {"tea": near.Kind.Used(1)}
    assert cup.name == "tea!"


def test_a_field_that_stays_in_its_file_is_not_there(values: ModuleType):
    meter = values.Meter("m")
    assert (meter.tick(2), meter.tick(3), meter.name) == (1, 2, "m")
    assert repr(meter) == "Meter(name='m')"

    assert not hasattr(meter, "_ticks")
    refused(lambda: values.Meter("m", []), TypeError)
    refused(lambda: values.Meter("m", _ticks=[]), TypeError)


def test_what_is_lent_is_a_value_for_python(values: ModuleType):
    papers = [values.Paper((1, 2.0)), values.Paper((3, 4.0))]
    drawer = values.Drawer(["ab", "long one", "other"], papers)

    assert drawer.first() == "ab" and values.longer("a", "bc") == "bc"
    assert drawer.long() == ["long one", "other"] and drawer.paper(2) is None
    assert drawer.paper(1).size == (3, 4.0) and list(drawer.all()) == drawer.names

    names = drawer.all()
    names.append("x")
    assert names == ["ab", "long one", "other", "x"]
    assert drawer.names == ["ab", "long one", "other"]
    drawer.paper(1).copies = 3
    assert papers[1].copies == 3
    drawer.names = []
    assert "empty" in refused(drawer.first, values.Lost)


MAYBE = """export Item, raised, kept to python


class Item:
    name: str
    count: int = 0


def raised(mutable one: Item | None = None) -> int:
    if one is None:
        return 0
    one.count += 1
    return one.count


def kept(mutable one: Item | None) -> Item | None:
    if one is not None:
        one.count += 10
    return one
"""


def test_an_object_that_may_be_none_changes_for_python():
    """Python sees the change of the very object, and may leave it out."""
    source = Path(tempfile.mkdtemp()) / "maybe_shop.crn"
    source.write_text(MAYBE, encoding="utf-8")
    shop = build_extension("maybe_shop", to_rust(source))
    tea = shop.Item("tea")

    assert [shop.raised(tea), shop.raised(tea), shop.raised(), shop.raised(None)] == [1, 2, 0, 0]
    assert shop.kept(tea) == tea and tea.count == 12
    assert shop.kept(None) is None
