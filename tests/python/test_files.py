"""`carnelian run` for a program of several files, which take names from each other."""

import subprocess
import sys
import tempfile
from collections.abc import Iterator
from pathlib import Path

import pytest

SHOP = """
from .kv.store import Store, Missing, LIMIT

class Shop:
    store: Store

    def price(self, name: str) -> float raises Missing, ParseError:
        return self.store.find(name) * float("2") or raise

def limited(xs: list[int], limit: int = LIMIT) -> list[int]:
    return xs[:limit]
"""

STORE = """
from ..names import shown, Table

LIMIT = 2

class Missing(Exception):
    name: str

class Store:
    entries: list[tuple[str, float]]

    def find(self, name: str) -> float raises Missing:
        for one, price in self.entries:
            if one == name:
                return price
        raise Missing(shown(name))

    def add(mutable self, name: str, price: float):
        self.entries.append((name, price))

def sizes(table: Table) -> list[int]:
    return [len(row) for row in table.values()]
"""

NAMES = """
type Table = dict[str, list[int]]

def shown(name: str) -> str:
    return f"<{name}>"
"""

MAIN = """
from .shop import Shop, limited
from .kv.store import Missing as Gone, sizes, Store
from .names import Table

def main():
    shop = Shop(Store([]))
    shop.store.add("tea", 2.5)
    for name in ["tea", "cup"]:
        try:
            print(shop.price(name))
        except Gone as error:
            print("no", error.name)
        except ParseError:
            print("never")
    table: Table = {"a": [1, 2, 3]}
    print(limited(table["a"]), sizes(table), shop, Store([]))
"""

PRINTED = """5.0
no <cup>
[1, 2] [3] Shop(store=Store(entries=[('tea', 2.5)])) Store(entries=[])
"""


@pytest.fixture
def folder() -> Iterator[Path]:
    """An empty folder that is gone after the test."""
    with tempfile.TemporaryDirectory() as made:
        yield Path(made)


def run(folder: Path, **files: str) -> tuple[int, str, str]:
    """Writes files, `__` standing for a folder, and runs `main`. Gives its code and texts."""
    for name, text in files.items():
        file = folder / f"{name.replace('__', '/')}.crn"
        file.parent.mkdir(exist_ok=True)
        file.write_text(text.lstrip(), encoding="utf-8")

    command = [sys.executable, "-m", "carnelian", "run", "main.crn"]
    ran = subprocess.run(command, cwd=folder, capture_output=True, encoding="utf-8", check=False)
    return ran.returncode, ran.stdout, ran.stderr


def test_a_program_of_several_files_runs(folder: Path):
    files = {"shop": SHOP, "kv__store": STORE, "names": NAMES, "main": MAIN}
    assert run(folder, **files) == (0, PRINTED, "")


def test_a_stop_in_another_file_names_that_file(folder: Path):
    more = "def first(xs: list[int]) -> int:\n    return xs[0]\n"
    main = "from .more import first\n\ndef main():\n    print(first([]))\n"
    code, _, said = run(folder, more=more, main=main)
    assert (code, said) == (101, "more.crn:2: there is no item 0 in a list of 0\n")


def test_what_another_file_changes_and_keeps_is_known(folder: Path):
    more = "def add(mutable xs: list[int]):\n    xs.append(1)\n"
    lines = ["a = [0]", "b = {1: a}", "add(a)", "print(b)"]
    main = "from .more import add\n\ndef main():\n    " + "\n    ".join(lines) + "\n"
    code, _, said = run(folder, more=more, main=main)
    assert code == 1
    assert "`a` is also in `b`, and both would change" in said


READING = """
class Empty(Exception):
    pass

class Reader:
    texts: list[str]

    def number(self, at: int) -> int raises ParseError:
        return int(self.texts[at]) or raise

def number(text: str) -> int raises ParseError:
    return int(text) or raise

def first(texts: list[str]) -> int raises Empty, ParseError:
    if len(texts) == 0:
        raise Empty("no text")
    return number(texts[0]) or raise
"""

READS = """
from .reading import Empty, Reader, first, number

class Closed(Exception):
    pass

def passed(text: str) -> int raises ParseError:
    return number(text) or raise

def both(texts: list[str]) -> int raises Empty, ParseError, Closed:
    if len(texts) > 2:
        raise Closed("too many")
    return first(texts) + Reader(texts).number(0) or raise

def other(text: str) -> int raises Closed:
    return number(text) or raise Closed("closed")

def main():
    for texts in [["4"], ["x"], [], ["1", "2", "3"]]:
        try:
            print(both(texts))
        except ParseError as error:
            print("no number:", error)
        except (Empty, Closed) as error:
            print(error)
    for text in ["5", "y"]:
        try:
            print(passed(text), number(text))
        except ParseError as error:
            print(error)
        try:
            print(other(text), first([text]))
        except Exception as error:
            print("any:", error)
"""

READ = """8
no number: "x" is no int
no text
too many
5 5
5 5
"y" is no int
any: closed
"""


def test_an_error_of_the_language_passes_through_files(folder: Path):
    assert run(folder, reading=READING, main=READS) == (0, READ, "")


@pytest.mark.parametrize(
    ("line", "message"),
    [
        ("from .nowhere import a", "there is no nowhere.crn"),
        ("from .more import missing", "`more` has no `missing`"),
        ("from .more import _own", "`_own` stays in its file, because it begins with `_`"),
        ("from .main import main", "main.crn takes names from this one too"),
        ("from .back import a", "takes names from this one too"),
        (
            "from .wrong import a",
            "there is a mistake in wrong.crn, which `carnelian check wrong.crn`",
        ),
        ("from ..above import a", "this leads out of the folder that the program is in"),
        ("from .more import first, first", "there is another `first` above"),
    ],
)
def test_what_cannot_be_taken_is_said(folder: Path, line: str, message: str):
    files = {
        "more": "def first() -> int:\n    return 1\n\ndef _own() -> int:\n    return 2\n",
        "back": "from .main import main\n\na = 1\n",
        "wrong": "a: int = 'x'\n",
        "main": f"{line}\n\ndef main():\n    pass\n",
    }
    code, _, said = run(folder, **files)
    assert code == 1
    assert message in said


PRIVATE = """
class _Item:
    value: str

class Parser:
    name: str = "p"
    _items: list[_Item] = []
    _last: _Item | None = None

    def add(mutable self, one: str):
        self._items.append(_Item(one))
        self._last = _Item(one)

    def size(self) -> int:
        return len(self._items)

    def _secret(self) -> int:
        return 1

def filled(names: list[str]) -> Parser:
    return Parser(_items=[_Item(name) for name in names])

def test_foo():
    assert filled(["a"]).size() == 1
"""

USES_PRIVATE = """
from .private import Parser, filled

def main():
    parser = Parser()
    parser.add("x")
    print(parser.size(), parser.name, Parser("q").name, filled(["a", "b"]).size())
"""


def test_an_object_has_parts_that_stay_in_their_file(folder: Path):
    assert run(folder, private=PRIVATE, main=USES_PRIVATE) == (0, "1 p q 2\n", "")


@pytest.mark.parametrize(
    ("line", "name"),
    [
        ("Parser(_items=[])", "_items"),
        ("print(len(parser._items))", "_items"),
        ("parser._items = []", "_items"),
        ("parser._items.clear()", "_items"),
        ("print(parser._secret())", "_secret"),
    ],
)
def test_what_stays_in_its_file_is_refused(folder: Path, line: str, name: str):
    main = f"from .private import Parser\n\ndef main():\n    parser = Parser()\n    {line}\n"
    code, _, said = run(folder, private=PRIVATE, main=main)
    assert code == 1
    assert f"`{name}` stays in its file, because it begins with `_`" in said


def test_a_test_of_another_file_is_no_function(folder: Path):
    main = "from .private import test_foo as foo\n\ndef main():\n    foo()\n"
    code, _, said = run(folder, private=PRIVATE, main=main)
    assert code == 1
    assert "`test_foo` is a test, which is only there when tests run" in said


BASE_RICH = """
type Scores = list[int]

BONUS = 10

enum Mood:
    Calm
    Loud

class Bad(Exception):
    why: str

class Empty(Exception):
    pass

class Speaker:
    name: str
    mood: Mood = Mood.Calm

    def total(self, xs: Scores) -> int:
        extra = BONUS if self.mood == Mood.Loud else 0
        return sum(xs) + extra

    def load(self, text: str) -> int raises Bad, Empty:
        if not text:
            raise Empty()
        if text == "x":
            raise Bad("x")
        return len(text)
"""

CHILD_RICH = """
from .base import Speaker, Mood, Bad, Empty

class LoudSpeaker(Speaker):
    def load(self, text: str) -> int raises Bad, Empty:
        if text == "boom":
            raise Bad("boom")
        return super().load(text) + 1 or raise
"""

MAIN_RICH = """
from .base import Speaker, Mood, Bad, Empty
from .child import LoudSpeaker

def check(s: any Speaker, text: str) -> int raises Bad, Empty:
    return s.load(text) or raise

def main():
    a = Speaker("a", Mood.Loud)
    b = LoudSpeaker("b")
    print(a.total([1, 2]), b.total([1, 2]))
    speakers: list[any Speaker] = [a, b]
    for one in speakers:
        for t in ["hi", "", "x", "boom"]:
            try:
                print(check(one, t))
            except Bad as e:
                print("bad", e.why)
            except Empty:
                print("empty")
"""


def test_cross_file_inheritance_with_aliases_enums_consts_and_errors(folder: Path):
    expected = "13 3\n2\nempty\nbad x\n4\n3\nempty\nbad x\nbad boom\n"
    assert run(folder, base=BASE_RICH, child=CHILD_RICH, main=MAIN_RICH) == (0, expected, "")


def test_overriding_blocked_method_allows_cross_file_inheritance(folder: Path):
    base = """
def _secret() -> int:
    return 42

class Base:
    x: int

    def ok(self) -> int:
        return self.x

    def hidden(self) -> int:
        return _secret() + self.x
"""
    main = """
from .base import Base

class Sub(Base):
    def hidden(self) -> int:
        return self.x + 1

def main():
    s = Sub(5)
    print(s.ok(), s.hidden())
"""
    assert run(folder, base=base, main=main) == (0, "5 6\n", "")


@pytest.mark.parametrize(
    ("base", "main", "expected"),
    [
        (
            "struct Point:\n    x: int\n",
            "from .base import Point\nclass Sub(Point):\n    y: int\ndef main():\n    pass\n",
            "`Point` is a struct, and nothing is a kind of it",
        ),
        (
            "class Boom(Exception):\n    msg: str\n",
            "from .base import Boom\nclass Sub(Boom):\n    code: int\ndef main():\n    pass\n",
            "an error is a kind of no other class so far",
        ),
        (
            "class Box[T]:\n    item: T\n",
            "from .base import Box\nclass Sub(Box):\n    y: int\ndef main():\n    pass\n",
            "`Box` leaves a type open, and nothing is a kind of it",
        ),
        (
            "class Base:\n    x: int\n    def f(self) -> int:\n        return self.x\n",
            "from .base import Base\n"
            "class Sub(Base):\n    def f(self, y: int) -> int:\n        return y\n"
            "def main():\n    pass\n",
            "`Base` has another `f`: take and give the same, or use another name",
        ),
        (
            "def _helper() -> int:\n    return 1\n"
            "class Base:\n    x: int\n    def f(self) -> int:\n        return _helper()\n",
            "from .base import Base\nclass Sub(Base):\n    y: int\ndef main():\n    pass\n",
            "cannot inherit `f` from `Base` because it uses `_helper`, which stays in its file",
        ),
        (
            "def _helper() -> int:\n    return 1\n"
            "class Base:\n    x: int\n    def f(self) -> int:\n        return _helper()\n",
            "from .base import Base\n"
            "class Sub(Base):\n    def f(self) -> int:\n        return super().f()\n"
            "def main():\n    pass\n",
            "cannot call `super().f` of `Base` because it uses `_helper`, which stays in its file",
        ),
        (
            "class Base:\n    x: int\n"
            "    def f(self) -> int:\n        rust:\n            return self.x;\n",
            "from .base import Base\nclass Sub(Base):\n    y: int\ndef main():\n    pass\n",
            "cannot inherit `f` from `Base` because it has a `rust:` body",
        ),
        (
            "class Base:\n    x: int\n",
            "from .base import Base\nexport Sub to python\n"
            "class Sub(Base):\n    y: int\ndef main():\n    pass\n",
            "Python does not get `Sub` so far, which is a kind of another",
        ),
        (
            "class Base:\n    def f(self, xs: list[int]) -> list[int]:\n        return []\n",
            "from .base import Base\nclass Sub(Base):\n"
            "    def f(self, xs: list[int]) -> list[int]:\n        return xs\n"
            "def main():\n    pass\n",
            "and the other file does not know that",
        ),
        (
            "class Base:\n    x: int\n    _secret: int = 1\n",
            "from .base import Base\n"
            "def peek(b: any Base) -> int:\n    return b._secret\n"
            "def main():\n    pass\n",
            "`_secret` stays in its file, because it begins with `_`",
        ),
    ],
)
def test_cross_file_inheritance_refuses_invalid_cases(
    folder: Path, base: str, main: str, expected: str
):
    code, _, said = run(folder, base=base, main=main)
    assert code == 1
    assert expected in said


def test_constants_of_other_files_stand_in_texts(folder: Path):
    names = 'RATE = 44100\nTITLE = "tone"\nPART = 0.5\n'
    main = (
        "from .names import PART, RATE, TITLE\n"
        "def main():\n"
        '    print(f"rate={RATE} {TITLE:>6} {PART:.2f} {TITLE!r} {RATE=}")\n'
        "    print(RATE, TITLE)\n"
    )
    code, out, said = run(folder, names=names, main=main)
    assert code == 0, said
    assert out.splitlines() == ["rate=44100   tone 0.50 'tone' RATE=44100", "44100 tone"]
