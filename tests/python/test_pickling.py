"""Exported objects go through `pickle`, in one process and into another one that Python spawns."""

import subprocess
import sys
import tempfile
from collections.abc import Iterator
from pathlib import Path

import pytest

ZOO = """
from .price import Price

export Kind, Shape, Animal, Item, Box, Team, Node, Pair, Words, Alone, Parts to python
export Counted, started, shown, Lost, lose to python

enum Kind:
    Small
    Big

enum Shape:
    Circle(radius: float, tags: list[str])
    Many(all: list[Shape])
    Both(left: Shape, right: Shape)
    Empty

class Animal:
    name: str
    _age: int

    def __init__(self, name: str):
        print(f"makes {name}")
        self.name = name.upper()
        self._age = len(name)

    def older(mutable self) -> int:
        self._age += 1
        return self._age

class Item:
    id: int
    tags: list[str]

class Box:
    first: own Item
    rest: own list[own Item]
    by: own dict[str, own Item]

class Team:
    lead: Animal
    all: list[Animal]
    _seen: dict[str, set[int]]
    shape: Shape
    kind: Kind | None
    pair: tuple[int, Animal]
    tags: list[str]
    same: list[str]
    rows: list[list[int]]
    price: Price

    def seen(self) -> str:
        return str(self._seen)

    def add(mutable self, text: str):
        self.tags.append(text)

class Node:
    value: int
    next: Node | None

class Pair:
    first: Node
    second: Node

class Words:
    object: int
    shared: str
    whole: bool

class Alone:
    shared: int

class Parts:
    parts: list[int]

class Counted:
    big: bigint
    data: bytes
    exact: list[f32]
    half: float
    nothing: list[int | None]

class Lost(Exception):
    what: str
    at: int

def started(name: str) -> Team:
    lead = Animal(name)
    words = ["a", "b"]
    seen = {"z": {3, 1, 2}, "a": {7}}
    pair = (1, lead)
    all = [lead, Animal("bo")]
    return Team(lead, all, seen, Shape.Empty, Kind.Big, pair, words, words, [[1], [2, 3]], Price(5))

def shown(team: Team) -> str:
    return f"{team.lead.name} {team.all[1].name} {team.price.cents}"

def lose() raise Lost:
    raise Lost("key", 3)
"""

PRICE = """
export Price to python

class Price:
    cents: int
"""

HIDDEN = """
export Keeper, Either, Plan, Pet, Owner, Empty, Words, Chain, with_dog to python

class Secret:
    text: str

class Keeper:
    name: str
    _secret: Secret = Secret("x")

class Either:
    id: int
    _one: int | Secret = 1

enum Plan:
    Plain(size: int)
    Odd(type: str, one: int | None, key: dict[str, int])

class Pet:
    name: str

class Dog(Pet):
    tricks: int

class Owner:
    pet: Pet
    pets: list[Pet]

class Empty:
    def size(self) -> int:
        return 0

class Words:
    type: str
    move: list[str]
    impl: dict[tuple[int, str], list[str]]
    maybe: list[str] | None
    deep: list[dict[str, list[Pet]]]

class Chain:
    at: int
    rest: own list[own Chain]

def with_dog() -> Owner:
    return Owner(Dog("rex", 2), [Pet("a")])
"""

NATIVE = """
from std.datetime import Date, DateTime, TimeDelta
from std.decimal import Decimal
from std.json import Json
from std.uuid import Uuid

export Order, Pin, Ring, Way, closed, order to python

class Pin:
    at: int

enum Way:
    Round(to: Ring)
    Straight

class Ring:
    way: Way
    other: Ring | int

class Order:
    day: Date
    again: Date
    when: DateTime
    took: TimeDelta
    price: Decimal
    id: Uuid
    data: Json
    code: int | str | Pin
    same: Pin
    days: list[Date | str]
    by: dict[int | str, Decimal | None]
    _hidden: dict[str, Uuid]
    _mixed: int | bigint = 1
    _big: bigint = bigint(3)

    def hidden(self) -> str:
        return f"{self._mixed} {len(self._hidden)} {self._big}"

def order(day: Date, when: DateTime, took: TimeDelta, price: Decimal, id: Uuid) -> Order:
    pin = Pin(1)
    data = Json.Int(1)
    by: dict[int | str, Decimal | None] = {1: price, "1": None}
    made = Order(day, day, when, took, price, id, data, pin, pin, [day, "x"], by, {"a": id})
    made._mixed = bigint(2) ** 80
    made._big = bigint(2) ** 80
    return made

def closed(by_enum: bool) -> Ring:
    ring = Ring(Way.Straight, 1)
    if by_enum:
        ring.way = Way.Round(ring)
    else:
        ring.other = ring
    return ring
"""

START = """
import copy
import pickle
import sys

import carnelian

carnelian.allow_imports()
"""


@pytest.fixture
def folder() -> Iterator[Path]:
    """A folder with the modules."""
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder).resolve()
        (root / "shop").mkdir()
        (root / "shop" / "__init__.py").touch()
        (root / "shop" / "zoo.crn").write_text(ZOO.lstrip(), encoding="utf-8")
        (root / "shop" / "price.crn").write_text(PRICE.lstrip(), encoding="utf-8")
        (root / "native.crn").write_text(NATIVE.lstrip(), encoding="utf-8")
        (root / "hidden.crn").write_text(HIDDEN.lstrip(), encoding="utf-8")
        yield root


@pytest.fixture(params=["", "all"], ids=["nice", "plain"])
def both(request: pytest.FixtureRequest, monkeypatch: pytest.MonkeyPatch):
    """Both ways to write the Rust."""
    monkeypatch.setenv("CARNELIAN_PLAIN", request.param)


def says(folder: Path, program: str) -> list[str]:
    """What a program of Python prints."""
    (folder / "main.py").write_text(START + program, encoding="utf-8")
    command = [sys.executable, "main.py"]
    ran = subprocess.run(command, cwd=folder, capture_output=True, text=True, encoding="utf-8")
    assert ran.returncode == 0, ran.stdout + ran.stderr
    return ran.stdout.splitlines()


SHARED = """
from shop.zoo import *

team = started("ann")
circle = Shape.Circle(1.5, ["r"])
team.shape = Shape.Both(circle, Shape.Many([Shape.Empty, Shape.Circle(2.0, [])]))
team.lead.older()
print("---")
for protocol in range(6):
    again = pickle.loads(pickle.dumps(team, protocol))
    assert again == team and again is not team
    assert shown(again) == "ANN BO 5", shown(again)
    assert again.seen() == team.seen(), again.seen()
    assert again.lead.older() == 5
    assert again.pair[1].older() == 6 and again.all[0].older() == 7
    again.add("new")
    assert again.same == ["a", "b", "new"] and team.same == ["a", "b"]
    assert again.kind is Kind.Big and again.shape.left.radius == 1.5

    # What two objects share, they share afterwards, also in two wrappers of Python.
    lead, other, also = pickle.loads(pickle.dumps([team.lead, team, team.all[0]], protocol))
    lead.name = "x"
    assert other.lead.name == "x" and also.name == "x" and other.pair[1].name == "x"

    for one in [Kind.Small, Shape.Empty, Shape.Circle(1.0, ["a"]), team.shape]:
        assert pickle.loads(pickle.dumps(one, protocol)) == one
    assert pickle.loads(pickle.dumps(Shape.Empty, protocol)) is Shape.Empty
    named = [Kind, Shape.Circle, Animal, started]
    assert pickle.loads(pickle.dumps(named, protocol)) == named

    numbers = Counted(-(2**90), b"\\x00\\xff", [0.5, -0.0], float("inf"), [None, 3])
    back = pickle.loads(pickle.dumps(numbers, protocol))
    assert back == numbers and repr(back) == repr(numbers)
print("same")
"""


def test_sharing_stays(folder: Path, both):
    """All protocols give back equal objects that share what they shared, and run no `__init__`."""
    assert says(folder, SHARED) == ["makes ann", "makes bo", "---", "same"]


OWNED = """
from shop.zoo import *

box = Box(Item(1, ["a"]), [Item(2, []), Item(3, ["c"])], {"k": Item(4, [])})
for protocol in range(6):
    again = pickle.loads(pickle.dumps(box, protocol))
    assert again == box
    again.rest[0].id = 9
    assert box.rest[0].id == 2 and again.by["k"].id == 4
    try:
        pickle.dumps(box.rest[0], protocol)
    except TypeError as error:
        said = str(error)
    assert pickle.loads(pickle.dumps(copy.copy(box.rest[1]), protocol)).tags == ["c"]
print(said)
"""


def test_what_an_object_owns(folder: Path, both):
    """It goes with the object. Alone it would lose the one around it, so it does not go."""
    (said,) = says(folder, OWNED)
    assert "right inside of another object" in said and "copy.copy" in said


ROUNDS = """
from shop.zoo import *

node = Node(1, None)
node.next = Node(2, node)
for one in [node, node.next, [node], Pair(node, node.next), [node.next, node]]:
    try:
        pickle.dumps(one)
    except ValueError as error:
        print(error)
node.next = None
assert pickle.loads(pickle.dumps(node)) == node

# Two ways to one object are no circle.
end = Node(5, None)
again = pickle.loads(pickle.dumps((Node(1, end), Node(2, end))))
again[0].next.value = 6
assert again[1].next.value == 6

chain, tree = None, Shape.Empty
for at in range(3000):
    chain = Node(at, chain)
    tree = Shape.Both(tree, Shape.Empty)
for one in [chain, tree]:
    try:
        pickle.dumps(one)
    except RecursionError:
        print("too deep")
"""


def test_circles_are_refused(folder: Path, both):
    """A circle has an error of its own, and a long chain the one that Python has for its own."""
    circle = "this leads back to itself, which cannot be pickled"
    assert says(folder, ROUNDS) == [circle] * 5 + ["too deep"] * 2


AGAIN = """
import io
import threading

from shop.zoo import *

# What one pickler met says nothing about the way of the next.
one = Node(1, None)
two = Node(2, one)
before = pickle.Pickler(io.BytesIO())
before.dump(two)
two.next = None
one.next = two
for protocol in range(6):
    again = pickle.loads(pickle.dumps([one, two], protocol))
    again[1].value = 9
    assert again[0].next.value == 9
before.dump(one)
two.next = one
for root in [one, two]:
    try:
        print("took", pickle.dumps(root))
    except ValueError:
        pass

end = Node(0, None)
team = [Pair(Node(at, end), Node(-at, end)) for at in range(300)]
wrong = []


def work():
    for _ in range(20):
        again = pickle.loads(pickle.dumps(team))
        again[0].first.next.value = 5
        if again != team and again[299].second.next.value == 5:
            continue
        wrong.append(again)


threads = [threading.Thread(target=work) for _ in range(6)]
threading.excepthook = lambda args: wrong.append(args.exc_value)
for one in threads:
    one.start()
for one in threads:
    one.join()
print(wrong[:1])

for protocol in range(6):
    for one in [Words(1, "a", True), Alone(3), Parts([1])]:
        assert pickle.loads(pickle.dumps(one, protocol)) == one
"""


def test_picklers_do_not_disturb_each_other(folder: Path, both):
    """Several picklers and threads at once, and fields with the names of the steps."""
    assert says(folder, AGAIN) == ["[]"]


LINKED = """
from linked.zoo import *
import linked.zoo

team = started("ann")
print(Team.__module__, type(team.price).__module__, type(Shape.Empty).__module__)
assert pickle.loads(pickle.dumps(team)) == team
"""


def test_a_link_gives_the_name(folder: Path):
    """A folder that a link leads to has the name of the link, as that is what Python imports."""
    link, real = folder / "linked", folder / "shop"
    if sys.platform == "win32":
        subprocess.run(["cmd", "/c", "mklink", "/J", link, real], check=True, capture_output=True)
    else:
        link.symlink_to(real, target_is_directory=True)
    assert says(folder, LINKED)[-1] == "linked.zoo linked.price linked.zoo"


NAMES = """
from shop.zoo import *

price = started("a").price
assert "shop.price" not in sys.modules
print(Animal.__module__, Shape.Circle.__module__, Shape.Circle.__qualname__, type(price).__module__)
print(type(Shape.Empty).__module__, started.__module__, Lost.__module__)
data = pickle.dumps(price)
assert pickle.loads(data) == price
import shop.price
assert shop.price.Price is type(price)

try:
    lose()
except Lost as error:
    for protocol in range(6):
        again = pickle.loads(pickle.dumps(error, protocol))
        assert (type(again), str(again), again.what, again.at) == (Lost, str(error), "key", 3)
print("found")
"""


def test_everything_says_where_it_is_from(folder: Path, both):
    """The module of a class can be imported, also for a file that nobody imported yet."""
    assert says(folder, NAMES)[-3:] == [
        "shop.zoo shop.zoo Shape.Circle shop.price",
        "shop.zoo shop.zoo shop.zoo",
        "found",
    ]


ODD = """
from hidden import *

pet = Pet("a")
words = Words("t", ["m"], {(1, "x"): ["y"], (0, "w"): []}, None, [{"k": [pet, pet]}])
owner = Owner(pet, [pet, Pet("b")])
chain = Chain(1, [Chain(2, [Chain(3, [])]), Chain(4, [])])
odd = Plan.Odd("t", None, {"b": 1, "a": 2})
for protocol in range(6):
    for one in [words, owner, chain, odd, Plan.Odd("", 3, {})]:
        again = pickle.loads(pickle.dumps(one, protocol))
        assert again == one and repr(again) == repr(one), again
    words_again, pet_again = pickle.loads(pickle.dumps((words, pet), protocol))
    pet_again.name = "new"
    assert [one.name for one in words_again.deep[0]["k"]] == ["new", "new"]
    assert pickle.loads(pickle.dumps(Empty(), protocol)).size() == 0
words.maybe = []
assert pickle.loads(pickle.dumps(words)).maybe == []
try:
    print("took", pickle.dumps(with_dog()))
except TypeError as error:
    print(error)
"""


def test_every_kind_of_field(folder: Path, both):
    """Names that are words of Rust, fields that may be missing, and a class with a kind."""
    assert says(folder, ODD) == ["cannot pickle Dog, which stands where a Pet does"]


REFUSED = """
from hidden import *

for one in [Keeper("a"), Either(1)]:
    for protocol in range(6):
        try:
            print("took", pickle.dumps(one, protocol))
        except TypeError as error:
            said = str(error)
    print(said)


def refuses(make, *args):
    try:
        print("took", args, make(*args))
    except TypeError as error:
        return str(error)


make = Plan.__crn_unpickle
size = "Plain(size)"
for args in [(), (size,), (size, "x"), (size, 1, 2), ("Round", 1), (3, 4)]:
    refuses(make, "parts", args)
for step, given in [("parts", 3), ("whole", 3), ("other", (size, 3))]:
    refuses(make, step, given)
assert make("parts", (size, 3)) == Plan.Plain(3)

from shop.zoo import Animal, Item, Node
names = "name, _age"
for args in [(), (names, "x"), ("name", "x"), (names, 1, 2)]:
    refuses(Animal.__crn_unpickle, "parts", args)
for step, given in [("whole", 3), ("whole", None), ("other", (names, "x", 1)), ("parts", "x")]:
    refuses(Animal.__crn_unpickle, step, given)
print(refuses(Animal.__crn_unpickle, "parts", ("name", "x")))
for what in [Node.__crn_unpickle("shared", ["a", 3]), ["a"], 3]:
    refuses(Item.__crn_unpickle, "parts", ("id, tags", 1, what))
"""


def test_what_cannot_go_says_why(folder: Path, both):
    """The error names the field. What makes an object again takes nothing that does not fit."""
    assert says(folder, REFUSED) == [
        "cannot pickle Keeper: its field `_secret` holds a `Secret`, which Python does not have",
        "cannot pickle Either: its field `_one` holds a `Secret`, which Python does not have",
        "this Animal was pickled with the fields (name), and now it has (name, _age)",
    ]


VALUES = """
from datetime import date, datetime, timedelta, timezone
from decimal import Decimal
from uuid import UUID

from native import *

when = datetime(2027, 1, 1, 9, 30, 1, 5, timezone(timedelta(minutes=-90)))
data = {"a": [1, None, 2.5, {"b": "c"}], "d": True}
id = UUID(int=2**127 + 1)
one = order(date(2027, 1, 2), when, timedelta(-1, 2, 3), Decimal("-1.500"), id)
one.data = data
for protocol in range(6):
    again = pickle.loads(pickle.dumps(one, protocol))
    assert again == one and repr(again) == repr(one), again
    assert (again.day, again.when, again.took) == (date(2027, 1, 2), when, timedelta(-1, 2, 3))
    assert again.when.utcoffset() == timedelta(minutes=-90)
    assert (str(again.price), again.id, again.data) == ("-1.500", id, data)
    assert again.by == {1: Decimal("-1.500"), "1": None} and again.days == [date(2027, 1, 2), "x"]
    again.code.at = 7
    assert again.same.at == 7 and one.same.at == 1
    assert again.hidden() == f"{2**80} 1 {2**80}", again.hidden()
for by_enum in [False, True]:
    try:
        print("took", pickle.dumps(closed(by_enum)))
    except (ValueError, RecursionError) as error:
        print(type(error).__name__, error)
"""


def test_standard_values_and_unions(folder: Path, both):
    """A value of `std` comes back as it was, and a union as the same one of its types."""
    circle = "ValueError this leads back to itself, which cannot be pickled"
    assert says(folder, VALUES) == [circle, circle]


SPAWNED = """
import multiprocessing
from concurrent.futures import ProcessPoolExecutor

from shop.zoo import *


def work(team, shape, items):
    team.add("child")
    return team, shape, shown(team), [item.id for item in items], items


if __name__ == "__main__":
    team = started("ann")
    item = Item(1, ["t"])
    circle = Shape.Circle(1.0, ["x"])
    context = multiprocessing.get_context("spawn")
    with ProcessPoolExecutor(1, mp_context=context) as pool:
        made = pool.submit(work, team, circle, [item, item]).result()
        back, shape, text, ids, items = made
        assert text == "ANN BO 5" and ids == [1, 1]
        assert back.same == ["a", "b", "child"] and team.same == ["a", "b"]
        items[0].id = 8
        assert items[1].id == 8 and shape == circle
        assert pool.submit(shown, team).result() == text
    print("came back")
"""


def test_a_spawned_process_gets_them(folder: Path, both):
    """An object goes to a process that starts anew, and comes back."""
    assert says(folder, SPAWNED)[-1] == "came back"
