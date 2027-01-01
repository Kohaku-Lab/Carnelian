"""Class patterns use the declared fields, with the same bindings as a field read."""

import contextlib
import io
import subprocess
import sys
from pathlib import Path

import pytest
from as_python import as_python
from test_run import run

POINT = """class Point:
    x: int
    y: int


class Box:
    point: Point


"""

SHAPES = POINT + """class Shift:
    a: int
    b: int

    def __init__(self, b: int, a: int):
        self.a = a
        self.b = b


def subject(n: int) -> Box:
    print("subject", n)
    return Box(Point(n, 2))


def accept(n: int) -> bool:
    print("guard", n)
    return n > 0


def read(n: int) -> int:
    match subject(n):
        case Box(point=Point(x=v, y=2) | Point(2, v)) as b if accept(v):
            return v + b.point.y
        case Box(point=Point(y=2) as p):
            return p.x
        case Box():
            return 0


def label(p: Point | None) -> str:
    return match p:
        case None: "none"
        case Point(1, y=y): str(y)
        case Point(x=x): str(x)


def main():
    print(read(0), read(2), read(-1))
    print(label(None), label(Point(1, 7)), label(Point(4, 5)))
    match Shift(1, 2):
        case Shift(a, b):
            print(a, b)
"""

FAMILY = """class Animal:
    age: int


class Dog(Animal):
    bark: int


class Puppy(Dog):
    size: int


class Cat(Animal):
    lives: int


class Cage:
    pet: Animal


def tell(animal: Animal) -> int:
    match animal:
        case Puppy(age=1, size=s):
            return animal.bark + s
        case Dog(bark=n) as dog if dog.bark > 0:
            return n + animal.bark
        case Cat(lives=n):
            return n
        case Animal(age=a):
            return a


def nested(cage: Cage) -> int:
    match cage:
        case Cage(pet=Dog() as dog):
            return dog.bark + cage.pet.bark
        case _:
            return -1


def main():
    print(tell(Animal(3)), tell(Dog(4, 8)), tell(Cat(5, 9)))
    print(tell(Puppy(1, 3, 4)), tell(Puppy(2, 5, 6)))
    print(nested(Cage(Dog(3, 7))), nested(Cage(Cat(8, 9))))
"""

CHANGES = POINT + """class Held:
    part: own Point


class Bag:
    items: list[int]


def edit(mutable box: Box):
    match box:
        case Box(point=p):
            p.x += 5


def bump(mutable h: Held):
    match h:
        case Held(part=p):
            p.x += 1


def change(mutable bag: Bag):
    match bag:
        case Bag(items=items):
            items.append(3)


def main():
    p = Point(2, 3)
    box = Box(p)
    edit(box)
    h = Held(Point(5, 2))
    bump(h)
    a = [1, 2]
    bag = Bag(a)
    change(bag)
    print(p.x, h.part.x, a)
"""


@pytest.mark.parametrize("program", [SHAPES, FAMILY, CHANGES], ids=["fields", "kinds", "aliases"])
def test_classes(tmp_path: Path, program: str):
    """Cover both ways of selecting fields, guards, nested classes and original objects."""
    said = io.StringIO()
    with contextlib.redirect_stdout(said):
        as_python(program).main()
    assert said.getvalue()
    assert run(tmp_path, program) == (0, said.getvalue(), "")


def test_generic_and_union(tmp_path: Path):
    """A generic field has the actual type, and a union member still exposes the same fields."""
    program = POINT + """class Pair[T]:
    item: T


def value(p: Pair[int]) -> int:
    match p:
        case Pair(item=n):
            return n + 1


def union(p: Point | str) -> str:
    match p:
        case Point(x=1, y=n):
            return str(n)
        case Point() as other:
            return str(other.x)
        case str(text):
            return text


def main():
    print(value(Pair(5)), union(Point(1, 2)), union(Point(3, 4)), union("tea"))
"""
    assert run(tmp_path, program) == (0, "6 2 3 tea\n", "")


@pytest.mark.parametrize(
    ("pattern", "reason"),
    [
        ("Point(z=n)", "no such part"),
        ("Point(x=a, x=b)", "twice"),
        ("Point(x=a, b)", "positional"),
        ("Point(a)", "holds 2"),
        ("Point(name, name)", "two names"),
        ("Point(x=a) | Point(x=b)", "same names"),
        ('Point(x="wrong")', "int"),
        ("Box()", "this case is for"),
        ("Point(x=1)", "no case"),
        ("Point() if p.y > 0", "no case"),
        ("Point(x=n):\n            return\n        case Point(y=0)", "everything"),
    ],
)
def test_invalid_cases(tmp_path: Path, pattern: str, reason: str):
    """A class pattern is checked against the actual fields and the other arms."""
    program = (
        POINT + f"def read(p: Point):\n    match p:\n        case {pattern}:\n            pass\n"
    )
    rejected(tmp_path, program, reason)


def test_generic_alias(tmp_path: Path):
    """An alias with a different concrete type cannot match the subject."""
    program = """class Pair[T]:
    item: T


type Words = Pair[str]


def read(value: Pair[int]):
    match value:
        case Words():
            pass
"""
    rejected(tmp_path, program, "this case is for")


def test_read_only(tmp_path: Path):
    """Matching does not give access to change a read-only parameter."""
    rejected(tmp_path, CHANGES.replace("mutable box", "box"), "mutable")


def rejected(tmp_path: Path, program: str, reason: str):
    """The checker rejects this case at the source, before Rust is compiled."""
    (tmp_path / "main.crn").write_text(program, encoding="utf-8")
    result = subprocess.run(
        [sys.executable, "-m", "carnelian", "check", "main.crn"],
        cwd=tmp_path,
        capture_output=True,
        encoding="utf-8",
    )
    assert result.returncode == 1 and reason in result.stderr, result.stderr
