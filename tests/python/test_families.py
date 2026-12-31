"""A class has the fields of those above it, wherever they are written."""

from pathlib import Path

import pytest
from test_run import run

ANIMALS = """class _Base:
    seen: list[str]

    def note(mutable self, word: str) -> int:
        self.seen.append(word)
        return len(self.seen)


class Animal(_Base):
    name: str
    hp: int
    _tag: str | None = None
    _secret: int = 7

    def mark(mutable self, word: str):
        self._tag = word
        self._secret += 1

    def marked(self) -> str:
        return f"{self._tag} {self._secret}" if self._tag is not None else "-"


class Made:
    total: int
    parts: list[int]

    def __init__(self, a: int, b: int):
        self.total = a + b
        self.parts = [a, b]
"""

DOGS = """from .animals import Animal, Made


class Dog(Animal):
    tricks: list[str] = []
    fleas: own list[int] = []
    friend: Dog | None = None

    def swap(mutable self, by: int):
        self.hp, self.name = self.hp + by, self.name + "!"
        self.tricks.append(self.name)
        self.fleas.append(self.hp)


class Puppy(Dog):
    animal: str = "small"
    weeks: int = 1


class More(Made):
    extra: str

    def __init__(self, a: int, extra: str):
        super().__init__(a, 2)
        self.extra = extra
        self.total += 100
"""

ZOO = """from .animals import Animal
from .dogs import Dog, More, Puppy


def main():
    dog = Dog([], "Rex", 3)
    dog.swap(4)
    print(dog.note("a"), dog.note("b"), dog.seen, dog.fleas, dog.tricks)
    dog.mark("red")
    print(dog.marked(), dog.name, dog.hp)

    puppy = Puppy([], "Pip", 1, animal="tiny")
    puppy.swap(1)
    puppy.friend = dog
    dog.friend = dog
    puppy.animal += "?"
    print(puppy.animal, puppy.weeks, puppy.name, puppy.hp)

    # One copy keeps the ring, and has nothing in common with this one.
    other = clone(puppy)
    other.fleas.append(5)
    first = other.friend
    if first is not None:
        first.hp = 99
        second = first.friend
        if second is not None:
            print(dog.hp, puppy.fleas, other.fleas, second.hp, other.marked())

    fleas = puppy.fleas
    fleas.append(6)
    fleas[0] = 40
    print(puppy.fleas, len(puppy.fleas))

    more = More(1, "x")
    print(more, more == More(1, "x"), more == More(2, "x"))
    small = Puppy([], "A", 1)
    print(Animal([], "Cow", 2).note("c"), small == Puppy([], "A", 1), small == Puppy([], "A", 2))
"""

RECORDS = """from std.csv import parse_csv, to_csv
from std.json import parse_json, to_json


class Place:
    city: str
    zip: int


class Shop(Place):
    name: str
    open: bool = True


class Kiosk(Shop):
    size: float = 1.5


def main():
    shop = Kiosk("Bonn", 5, "K")
    print(to_json(shop))
    one: Kiosk = parse_json('{"city": "Ulm", "name": "Z", "zip": 9}') or stop
    print(one)
    rows: list[Shop] = parse_csv("name,city,zip\\na,b,1\\nc,d,2\\n") or stop
    print(rows, to_csv(rows))
"""

PLACES = """class Place:
    city: str
    zip: int


class Town(Place):
    size: int
"""

DERIVED = '''from rust.clap import Parser
from rust.serde import Deserialize, Serialize
from rust.serde_json import from_str, to_string

from .places import Town


@derive(Deserialize, Serialize)
class Shop(Town):
    name: str


class Common:
    """What every command takes."""

    level: int


@derive(Parser)
class Args(Common):
    """What this one takes."""

    word: str


def main():
    shop = Shop("Bonn", 5, 3, "K")
    print(to_string(shop) or stop)
    one: Shop = from_str('{"size": 1, "name": "Z", "city": "Ulm", "zip": 9}') or stop
    print(one)
    args = Args.try_parse_from(["it", "3", "yes"]) or stop
    print(args.level, args.word)
'''


@pytest.fixture(autouse=True, params=["", "all"], ids=["tidy", "plain"])
def _form(request: pytest.FixtureRequest, monkeypatch: pytest.MonkeyPatch):
    """Runs each program as it is written for people, and as it comes from the steps."""
    monkeypatch.setenv("CARNELIAN_PLAIN", request.param)


def test_a_class_has_what_is_above_it_in_another_file(tmp_path: Path):
    """Private fields, two that change together, a ring, parts, and one named as a class above."""
    (tmp_path / "animals.crn").write_text(ANIMALS, encoding="utf-8")
    (tmp_path / "dogs.crn").write_text(DOGS, encoding="utf-8")
    code, out, wrong = run(tmp_path, ZOO)
    assert (code, wrong) == (0, "")
    assert out.splitlines() == [
        "1 2 ['a', 'b'] [7] ['Rex!']",
        "red 8 Rex! 7",
        "tiny? 1 Pip! 2",
        "7 [2] [2, 5] 99 -",
        "[40, 6] 2",
        "More(total=103, parts=[1, 2], extra='x') True False",
        "1 True False",
    ]


def test_inherited_private_type_is_reported_at_the_class(tmp_path: Path):
    """A private field type prevents importing the fields and the methods that read them."""
    animals = """class _Tag:
    word: str


class Animal:
    _tag: _Tag | None = None

    def mark(mutable self, word: str):
        self._tag = _Tag(word)

    def marked(self) -> str:
        return self._tag.word if self._tag is not None else "-"
"""
    (tmp_path / "animals.crn").write_text(animals, encoding="utf-8")
    dogs = """from .animals import Animal


class Dog(Animal):
    age: int = 1


class Puppy(Dog):
    weeks: int = 2
"""
    code, out, wrong = run(tmp_path, dogs)
    assert (code, out) == (1, "")
    assert wrong.strip().splitlines() == [
        "main.crn:4:7: type: `Dog` cannot inherit from `Animal` because it uses `_Tag`, "
        "which stays in its file",
        "  |",
        "4 | class Dog(Animal):",
        "  |       ^^^",
        "  = have one, and call it: animal: Animal",
    ]


def test_json_and_csv_have_all_fields_side_by_side(tmp_path: Path):
    """What a class has from above is no object of its own in a text."""
    code, out, wrong = run(tmp_path, RECORDS)
    assert (code, wrong) == (0, "")
    assert out.splitlines()[:3] == [
        '{"city":"Bonn","zip":5,"name":"K","open":true,"size":1.5}',
        "Kiosk(city='Ulm', zip=9, name='Z', open=True, size=1.5)",
        "[Shop(city='b', zip=1, name='a', open=True), Shop(city='d', zip=2, name='c', open=True)]"
        " city,zip,name,open",
    ]


def test_what_rust_derives_has_all_fields_side_by_side(tmp_path: Path):
    """The classes above get the traits that one below asks for, also in another file."""
    (tmp_path / "places.crn").write_text(PLACES, encoding="utf-8")
    code, out, wrong = run(tmp_path, DERIVED)
    assert (code, wrong) == (0, "")
    assert out.splitlines() == [
        '{"city":"Bonn","zip":5,"size":3,"name":"K"}',
        "Shop(city='Ulm', zip=9, size=1, name='Z')",
        "3 yes",
    ]
