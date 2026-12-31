"""Classes with others below them, each in a file of its own, and in Python."""

import subprocess
import sys
from pathlib import Path

import pytest
from test_run import run

ANIMAL = "class Animal:\n    name: str\n    tags: list[str] = []\n\n"
DOG = "from .animals import Animal\n\n\nclass Dog(Animal):\n    kept: list[Animal] = []\n\n"
MAIN = (
    "from .animals import Animal\nfrom .dogs import Dog\nfrom .uses import use\n\n\ndef main():\n"
)

WIDGET = """class Widget:
    name: str
    children: list[Widget] = []

    def draw(self) -> str:
        return self.name


class Window:
    root: Widget
"""

BUTTON = """from .widgets import Widget


class Button(Widget):
    on_click: () = lambda: print("clicked")

    def draw(self) -> str:
        self.on_click()
        return "button"
"""

SAYS = """
    def __repr__(self) -> str:
        return f"Button({self.name})"

    def __eq__(self, other: Widget) -> bool:
        return self.name == other.name
"""

FARM = """export Animal, Farm, make, feed, both, sounds, grow to python


class Animal:
    name: str
    hp: int = 3
    friend: Animal | None = None
    young: list[Animal] = []

    def sound(self) -> str:
        return "..."

    def told(self) -> str:
        return self.name + self.sound()


class _Dog(Animal):
    pack: list[_Dog] = []

    def sound(self) -> str:
        return "woof"


class Farm:
    all: list[Animal] = []

    def adopt(mutable self, one: Animal):
        self.all.append(one)


def make(dog: bool) -> Animal:
    return _Dog("d") if dog else Animal("a")


def feed(mutable one: Animal) -> str:
    one.hp += 1
    return one.told()


def both(a: Animal, b: Animal) -> bool:
    return a == b


def grow(mutable one: Animal):
    one.young.append(_Dog("young"))


def sounds(one: Animal) -> list[str]:
    return [one.sound()] + [young.sound() for young in one.young]
"""

USE = """import threading

import carnelian

carnelian.allow_imports()
import farm

a = farm.Animal("a", 5)
b = farm.Animal("a", 5)
print(a == b, farm.both(a, b), farm.feed(a), a.hp, farm.make(False).told())
one = farm.Farm()
one.adopt(a)
one.all[0].hp = 9
a.friend = b
b.friend = a
print(a.hp, a.friend.friend.name)
farm.grow(a)
said = []
all = [threading.Thread(target=lambda: said.append(farm.sounds(a))) for _ in range(4)]
[one.start() for one in all]
[one.join() for one in all]
print(said == [["...", "woof"]] * 4)
for ask in (lambda: farm.make(True), lambda: a.young[0]):
    try:
        print(ask())
    except TypeError as error:
        print(error)
"""


ROWS = """from std.sqlite import connect


class Animal:
    id: int
    name: str

    def sound(self) -> str:
        return "..."


class Dog(Animal):
    tricks: int = 0

    def sound(self) -> str:
        return "woof"


class Puppy(Dog):
    weight: float | None = None


def told(all: list[Animal]) -> list[str]:
    return [one.name + one.sound() for one in all]


def main():
    db = connect(":memory:") or stop
    db.execute(t"CREATE TABLE pets (id INTEGER, name TEXT, tricks INTEGER, weight REAL)") or stop
    names = ["rex", "bo"]
    for i, name in enumerate(names):
        db.execute(t"INSERT INTO pets VALUES ({i}, {name}, {i * 2}, {1.5})") or stop
    dogs = db.rows[Dog](t"SELECT id, name, tricks FROM pets ORDER BY id") or stop
    print(dogs)
    animals = db.rows[Animal](t"SELECT id, name FROM pets ORDER BY id") or stop
    for one in animals:
        print(one, one.sound())
    all: list[Animal] = []
    for one in dogs:
        all.append(one)
    puppies = db.rows[Puppy](t"SELECT id, name, tricks, weight FROM pets ORDER BY id") or stop
    for one in puppies:
        all.append(one)
        print(one)
    print(told(all))
    dog: Animal = dogs[1]
    db.execute(t"UPDATE pets SET name = {dog.name + dog.sound()} WHERE id = {dog.id}") or stop
    names = db.rows[str](t"SELECT name FROM pets ORDER BY id") or stop
    print(names)
"""


@pytest.fixture(autouse=True, params=["", "all"], ids=["tidy", "plain"])
def _form(request: pytest.FixtureRequest, monkeypatch: pytest.MonkeyPatch):
    """Runs each program as it is written for people, and as it comes from the steps."""
    monkeypatch.setenv("CARNELIAN_PLAIN", request.param)


def write(folder: Path, files: dict[str, str]):
    """Writes the files of a program beside its `main.crn`."""
    for name, text in files.items():
        (folder / f"{name}.crn").write_text(text, encoding="utf-8")


@pytest.mark.parametrize(
    ("above", "below", "use", "main", "expected"),
    [
        pytest.param(
            "    def see(mutable self, all: list[str]) -> int:\n        return len(all)\n",
            "    def see(mutable self, all: list[str]) -> int:\n        self.tags = all\n"
            "        return 0\n",
            "def use(mutable a: Animal, all: list[str]) -> int:\n"
            "    return a.see(all) + a.see(all[1:])\n",
            '    d = Dog("d")\n    a = Animal("a")\n    all = ["x", "y"]\n'
            "    print(use(d, all), use(a, all))\n    d.see(all)\n    all.append(d.name)\n"
            "    print(d.tags)\n",
            ["0 3", "['x', 'y', 'd']"],
            id="keeps_a_list",
        ),
        pytest.param(
            "    def meet(mutable self, other: Animal) -> str:\n        return other.name\n",
            "    def meet(mutable self, other: Animal) -> str:\n        self.kept.append(other)\n"
            '        return "kept"\n',
            "def use(mutable a: Animal, b: Animal) -> str:\n    return a.meet(b)\n",
            '    d = Dog("d")\n    e = Animal("e")\n    print(use(d, e))\n    e.name = "new"\n'
            "    print(d.kept[0].name)\n",
            ["kept", "new"],
            id="keeps_an_object",
        ),
        pytest.param(
            '    def all_tags(self) -> list[str]:\n        return ["new"]\n',
            "    def all_tags(self) -> list[str]:\n        return self.tags\n",
            "def use(a: Animal) -> int:\n    return len(a.all_tags())\n",
            '    print(use(Dog("a", ["t", "u"])), use(Animal("b")))\n',
            ["2 1"],
            id="gives_what_nobody_changes",
        ),
        pytest.param(
            '    KIND = "animal"\n\n    @classmethod\n    def made(cls) -> Animal:\n'
            '        return cls("made")\n\n'
            '    def sound(self) -> str:\n        return "..."\n',
            '    KIND = "dog"\n\n    def sound(self) -> str:\n        return "woof"\n',
            "def use(all: list[Animal]) -> str:\n"
            '    return " ".join([one.KIND + one.made().sound() for one in all])\n',
            '    print(use([Dog("d"), Animal("a")]), Animal.KIND)\n',
            ["dogwoof animal... animal"],
            id="has_things_of_its_class",
        ),
    ],
)
def test_a_class_below_does_more_in_another_file(
    tmp_path: Path, above: str, below: str, use: str, main: str, expected: list[str]
):
    """The file that calls the class above has never heard of the one below."""
    uses = f"from .animals import Animal\n\n\n{use}"
    write(tmp_path, {"animals": ANIMAL + above, "dogs": DOG + below, "uses": uses})
    code, out, wrong = run(tmp_path, MAIN + main)
    assert (code, wrong) == (0, "")
    assert out.splitlines() == expected


def test_what_a_class_below_gives_is_not_changed_behind_its_back(tmp_path: Path):
    """The mistake is told at the method that gives more, with the line that changes it."""
    above = '    def all_tags(self) -> list[str]:\n        return ["new"]\n'
    below = "    def all_tags(self) -> list[str]:\n        return self.tags\n"
    use = (
        "from .animals import Animal\n\n\ndef use(a: Animal):\n    tags = a.all_tags()\n"
        '    tags.append("x")\n'
    )
    write(tmp_path, {"animals": ANIMAL + above, "dogs": DOG + below, "uses": use})
    code, out, wrong = run(tmp_path, MAIN + '    use(Dog("a"))\n')
    assert (code, out) == (1, "")
    assert wrong.startswith("dogs.crn:7:9: type: `all_tags` gives something that others have")
    assert "uses.crn:6 calls that one" in wrong

    # Where the first line says it, everybody sees the change.
    changed = {
        name: text.replace("(self)", "(mutable self)")
        for name, text in (("a", above), ("b", below))
    }
    use = use.replace("a: Animal", "mutable a: Animal")
    write(
        tmp_path,
        {"animals": ANIMAL + changed["a"], "dogs": DOG + changed["b"], "uses": use},
    )
    code, out, wrong = run(
        tmp_path, MAIN + '    dog = Dog("a")\n    use(dog)\n    print(dog.tags)\n'
    )
    assert (code, out.strip(), wrong) == (0, "['x']", "")


def test_a_class_below_gives_what_the_one_above_has_no_field_for(tmp_path: Path):
    """Nothing in the class above says that an object may have such a list in it."""
    above = "class Animal:\n    hp: int\n\n    def tags(self) -> list[str]:\n        return []\n"
    below = (
        "from .animals import Animal\n\n\nclass Dog(Animal):\n    tricks: list[str]\n\n"
        "    def tags(self) -> list[str]:\n        return self.tricks\n"
    )
    use = "from .animals import Animal\n\n\ndef use(a: Animal) -> int:\n    xs = a.tags()\n"
    main = (
        "from .dogs import Dog\nfrom .uses import use\n\n\n"
        "def main():\n    print(use(Dog(1, [])))\n"
    )

    only_read = use + "    return len(xs)\n"
    write(tmp_path, {"animals": above, "dogs": below, "uses": only_read})
    assert run(tmp_path, main) == (0, "0\n", "")

    changed = use + '    xs.append("x")\n    return len(xs)\n'
    write(tmp_path, {"animals": above, "dogs": below, "uses": changed})
    code, out, wrong = run(tmp_path, main)
    assert (code, out) == (1, "")
    assert wrong.startswith("dogs.crn:7:9: type: `tags` gives something that others have")
    assert "uses.crn:6 calls that one" in wrong


def test_an_iterator_in_another_file_is_told_where_somebody_copies_it(tmp_path: Path):
    """Whoever only has such an object, and copies others, is not asked for more."""
    rules = (
        "trait Rule:\n    def allows(self, n: int) -> bool\n\n\n"
        "class Less(Rule):\n    most: int\n\n"
        "    def allows(self, n: int) -> bool:\n        return n < self.most\n"
    )
    by = (
        "from .rules import Rule\n\n\nclass By(Rule):\n    most: Iterator[int]\n\n"
        "    def allows(self, n: int) -> bool:\n        return n > 5\n\n\n"
        "def five() -> yield int:\n    yield 5\n"
    )
    main = (
        "from .by import By, five\nfrom .rules import Less, Rule\n\n\ndef main():\n"
        "    all: list[any Rule] = [Less(3), By(five())]\n    more = clone({what})\n"
        "    print([one.allows(9) for one in all])\n"
    )
    write(tmp_path, {"rules": rules, "by": by})
    assert run(tmp_path, main.format(what="Less(3)")) == (0, "[False, True]\n", "")

    code, out, wrong = run(tmp_path, main.format(what="all"))
    assert (code, out) == (1, "")
    assert wrong.startswith("by.crn:5:5: type: `most` cannot be copied, and main.crn:7 copies `By`")


def test_a_thing_in_another_one_is_not_kept_by_a_class_below(tmp_path: Path):
    """The caller has no pointer to give, and only the class below wants one."""
    above = (
        "    def meet(mutable self, other: Animal) -> str:\n        return other.name\n\n\n"
        "class Farm:\n    first: own Animal\n"
    )
    below = (
        "    def meet(mutable self, other: Animal) -> str:\n        self.kept.append(other)\n"
        '        return ""\n'
    )
    use = (
        "from .animals import Animal, Farm\n\n\n"
        "def use(mutable a: Animal, f: Farm) -> str:\n    return a.meet(f.first)\n"
    )
    write(tmp_path, {"animals": ANIMAL + above, "dogs": DOG + below, "uses": use})
    code, _, wrong = run(tmp_path, MAIN + '    d = Dog("d")\n    print(d.name)\n')
    assert code == 1
    assert wrong.startswith("uses.crn:5:19: type: `f.first` stands right in another object")


@pytest.mark.parametrize(
    ("line", "refusal"),
    [
        ("print(b.draw(), Window(b).root.draw())", ""),
        ("print(b)", "is not written as text, and main.crn:7 shows any Widget"),
        ('print(f"{Window(b)}")', "is not written as text, and main.crn:7 shows any Widget"),
        ("print(b == b)", "cannot be compared, and main.crn:7 compares any Widget"),
        ("print(b in b.children)", "cannot be compared, and main.crn:7 compares any Widget"),
        ("print(b.children.count(b))", "cannot be compared, and main.crn:7 compares any Widget"),
    ],
)
def test_a_field_that_cannot_is_told_only_when_somebody_asks(
    tmp_path: Path, line: str, refusal: str
):
    """A button has a function in it, and stands where a program may show or compare any widget."""
    main = (
        "from .buttons import Button\nfrom .widgets import Widget, Window\n\n\n"
        f'def main():\n    b: Widget = Button("b")\n    {line}\n'
    )
    write(tmp_path, {"widgets": WIDGET, "buttons": BUTTON})
    code, out, wrong = run(tmp_path, main)
    if not refusal:
        assert (code, out.splitlines(), wrong) == (0, ["clicked", "clicked", "button button"], "")
        return
    assert (code, out) == (1, "")
    assert wrong.startswith("buttons.crn:5:5: type: `on_click` ") and refusal in wrong

    write(tmp_path, {"buttons": BUTTON + SAYS})
    code, _, wrong = run(tmp_path, main)
    assert (code, wrong) == (0, "")


def test_a_field_that_no_json_has_is_told_at_the_class_below(tmp_path: Path):
    """The file that writes the text knows only the class above."""
    text = "from std.json import to_json\n\nfrom .widgets import Window\n\n\n"
    text += "def told(one: Window) -> str:\n    return to_json(one)\n"
    write(tmp_path, {"widgets": WIDGET, "buttons": BUTTON, "texts": text})
    main = (
        "from .buttons import Button\nfrom .texts import told\nfrom .widgets import Window\n\n\n"
        'def main():\n    print(told(Window(Button("b"))))\n'
    )
    code, _, wrong = run(tmp_path, main)
    assert code == 1
    assert wrong.startswith("buttons.crn:5:5: type: `on_click` cannot be represented in JSON")
    assert "texts.crn:7 writes any Widget" in wrong


@pytest.mark.parametrize("name", ["AnimalSelf", "AnyAnimalKind"])
@pytest.mark.parametrize("is_far", [False, True])
def test_a_name_that_rust_needs_for_a_family(tmp_path: Path, name: str, is_far: bool):
    """The class below may be the only reason, and stand in another file."""
    above = f"class {name}:\n    x: int = 1\n\n\nclass Animal:\n    name: str\n"
    below = "\n\nclass Dog(Animal):\n    tricks: int = 0\n"
    main = '\n\ndef main():\n    pet: Animal = Dog("d")\n    print(pet.name)\n'
    if is_far:
        write(tmp_path, {"animals": above, "dogs": "from .animals import Animal" + below})
        main = "from .animals import Animal\nfrom .dogs import Dog" + main
    else:
        main = above + below + main
    code, _, wrong = run(tmp_path, main)
    assert code == 1
    assert f"`{name}` is used by Rust for `Animal`, which others are a kind of" in wrong


@pytest.mark.parametrize(
    ("lines", "expected"),
    [
        (
            '    print(Farm(Dog("a")).first.name)\n',
            "`own Animal` has just the size of Animal, and this is Dog",
        ),
        ('    dogs = [Dog("a")]\n    print(count(dogs))\n', "dogs: list[Animal] = ..."),
        (
            '    pet = Dog("a")\n    if pet.name != "":\n        pet = Animal("b")\n'
            "    print(pet.name)\n",
            "give the name the type of both: Animal",
        ),
        (
            '    pet: Animal = Dog("a")\n    farm = Farm(Animal("b"))\n    farm.first = pet\n',
            "main.crn:22: cannot put Dog in own Animal; use Animal",
        ),
        (
            '    home = Home(Dog("a"))\n    same = home\n    if isinstance(home.pet, Dog):\n'
            '        same.pet = Animal("b")\n        print(home.pet.tricks)\n',
            "main.crn:24: this is no Dog any more",
        ),
    ],
    ids=["own_place", "list_of_dogs", "name_of_both", "own_place_later", "another_one_by_now"],
)
def test_a_dog_does_not_fit_everywhere(tmp_path: Path, lines: str, expected: str):
    """What the types show is a mistake at once, and the rest stops with its line."""
    program = (
        "class Animal:\n    name: str\n\n\nclass Dog(Animal):\n    tricks: int = 0\n\n\n"
        "class Farm:\n    first: own Animal\n\n\nclass Home:\n    pet: Animal\n\n\n"
        "def count(all: list[Animal]) -> int:\n    return len(all)\ndef main():\n"
    )
    code, _, wrong = run(tmp_path, program + lines)
    assert code != 0
    assert expected in wrong


def test_python_has_the_class_above_and_no_other(tmp_path: Path):
    """Objects of the class go both ways, also between threads, and those of one below stay here."""
    write(tmp_path, {"farm": FARM})
    (tmp_path / "use.py").write_text(USE, encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "use.py"], cwd=tmp_path, capture_output=True, encoding="utf-8", check=False
    )
    assert ran.returncode == 0, ran.stderr
    assert ran.stdout.splitlines() == [
        "True True a... 6 a...",
        "9 a",
        "True",
        "cannot export _Dog as Animal",
        "cannot export _Dog as Animal",
    ]


def test_rows_of_a_table_are_of_the_class_that_is_named(tmp_path: Path):
    """The columns of a class below are those of the one above and its own."""
    code, out, wrong = run(tmp_path, ROWS)
    assert (code, wrong) == (0, "")
    assert out.splitlines() == [
        "[Dog(id=0, name='rex', tricks=0), Dog(id=1, name='bo', tricks=2)]",
        "Animal(id=0, name='rex') ...",
        "Animal(id=1, name='bo') ...",
        "Puppy(id=0, name='rex', tricks=0, weight=1.5)",
        "Puppy(id=1, name='bo', tricks=2, weight=1.5)",
        "['rexwoof', 'bowoof', 'rexwoof', 'bowoof']",
        "['rex', 'bowoof']",
    ]
