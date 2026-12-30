"""`carnelian run` for a program of several files, which take names from each other."""

import os
import subprocess
import sys
import tempfile
from collections.abc import Iterator
from dataclasses import dataclass
from pathlib import Path

import pytest

STEPS = os.getenv("CARNELIAN_STEPS") == "1"

SHOP = """
from .kv.store import Store, Missing, LIMIT

class Shop:
    store: Store

    def price(self, name: str) -> float raise Missing, ParseError:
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

    def find(self, name: str) -> float raise Missing:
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


def test_union_members_have_the_same_type_across_modules(folder: Path):
    """Independent definitions share a Rust enum, even with reversed order and aliases."""
    assert (
        run(
            folder,
            first="def describe(key: str | int) -> str:\n    return str(key)\n",
            other='type Id = int | str\n\n\ndef key() -> Id:\n    return "tea"\n',
            main="""from .other import key, Id as Label
from .first import describe


def main():
    keys: list[Label] = [1, key()]
    print(describe(key()), keys)
""",
        )
        == (0, "tea [1, 'tea']\n", "")
    )


@pytest.mark.parametrize("special_first", [True, False])
def test_special_method_names_cannot_collide(folder: Path, special_first: bool):
    """Check ordinary and special methods in one type, an extension and inherited code."""
    first = '    def __str__(self) -> str:\n        return "special"\n'
    second = '    def text(self) -> str:\n        return "regular"\n'
    if not special_first:
        first, second = second, first

    base = "class Base:\n    value: int\n" + first
    for program in [
        base + second,
        "enum Choice:\n    Yes\n    No\n" + first + second,
        base + "\nimplement Base:\n" + second,
        "from .base import Base\n\nclass Child(Base):\n" + second,
    ]:
        code, _, said = run(folder, base=base, main=program + "\ndef main():\n    pass\n")
        assert code == 1, said
        assert "`__str__` and `text` have the same name in Rust" in said
        assert "rename `text`: my_text" in said


def test_the_constructor_and_new_have_different_rust_names(folder: Path):
    """An ordinary new method coexists with the constructor."""
    program = """
class A:
    x: int

    def __init__(self, x: int):
        self.x = x

    def new(self) -> int:
        return self.x

def main():
    print(A(7).new())
"""
    assert run(folder, main=program) == (0, "7\n", "")


def test_plain_enum_comparisons_take_the_other_value(folder: Path):
    """Checks both direct calls and trait comparisons of an imported enum."""
    levels = """
enum Level:
    Debug
    Info
    Error

    def rank(self) -> int:
        match self:
            case Level.Debug | Level.Info: return 1
            case Level.Error: return 2

    def __eq__(self, other: Level) -> bool:
        return self.rank() == other.rank()

    def __lt__(self, other: Level) -> bool:
        return self.rank() < other.rank()

    def __le__(self, other: Level) -> bool:
        return self.rank() <= other.rank()

    def __add__(self, other: Level) -> int:
        return self.rank() + other.rank()
"""
    main = """
from .levels import Level

def main():
    a, b, c = Level.Debug, Level.Info, Level.Error
    print(a == b, a != c, a < c, c > b, a <= b, c >= a, a + c)
    print([a] == [b], c in [a, b])
"""
    assert run(folder, levels=levels, main=main) == (
        0,
        "True True True True True True 3\nTrue False\n",
        "",
    )

    bad = levels.replace("other: Level", "other: int")
    code, _, why = run(folder, main=bad + "\ndef main():\n    pass\n")
    assert code != 0 and "def __eq__(self, other: Level) -> bool:" in why, why


def test_enum_order_is_available_to_collections_and_open_types(folder: Path):
    """Checks a custom order and rejects the same operations without it."""
    ranks = """
enum Rank:
    Value(value: int)

    def number(self) -> int:
        match self:
            case Rank.Value(n): return n

    def __lt__(self, other: Rank) -> bool:
        return self.number() > other.number()
"""
    main = """
from .ranks import Rank

def first[T: Ordered](a: T, b: T) -> T:
    return a if a < b else b

def main():
    a = Rank.Value(1)
    b = Rank.Value(3)
    values = [a, b, Rank.Value(2)]
    print([item.number() for item in sorted(values)])
    print(min(a, b).number(), max(values).number(), first(a, b).number())
    values.sort()
    print(values[0].number())
"""
    code, said, why = run(folder, ranks=ranks, main=main)
    assert (code, said) == (0, "[3, 2, 1]\n3 1 3\n3\n"), why

    code, _, why = run(folder, ranks=ranks.split("    def __lt__")[0], main=main)
    assert code != 0 and "Rank has no order" in why and "`first` takes what is Ordered" in why, why


SHOWN = """
def shown[T: Shown](one: T) -> str:
    return str(one)
"""


@dataclass
class User:
    """The Python counterpart of the class in the Shown examples."""

    name: str


def test_shown_across_files_accepts_nested_lists_and_explicit_text(folder: Path):
    """Checks values that both files can write and the repair for other values."""
    main = """
from .helper import shown

class User:
    name: str

def main():
    rows = [User("Ann")]
    print(shown([[1, 2]]), shown(str(rows)))
    print(shown(str([{"a": 1}])))
"""
    code, said, why = run(folder, helper=SHOWN, main=main)
    rows = [User("Ann")]
    assert (code, said) == (0, f"[[1, 2]] {rows}\n{[{'a': 1}]}\n"), why


@pytest.mark.parametrize(
    "value",
    ['[{"a": 1}]', '[User("Ann")]', '[[User("Ann")]]', '[(User("Ann"), 2)]', "[{1, 2}]"],
)
def test_imported_shown_checks_the_whole_list(folder: Path, value: str):
    """Rejects nested values that only the caller can write."""
    main = f"""
from .helper import shown
from .users import User

def main():
    print(shown({value}))
"""
    code, _, why = run(folder, helper=SHOWN, users="class User:\n    name: str\n", main=main)
    assert code == 1 and "`shown` takes what is Shown, and list[" in why, why
    assert "shown(str(value))" in why


def test_shown_repair_follows_the_parameter_type(folder: Path):
    """Converts individual list items and makes no suggestion for dictionary values."""
    helper = """
def joined[T: Shown](rows: list[T]) -> str:
    return ", ".join([str(one) for one in rows])

def lookup[T: Shown](items: dict[str, T]) -> str:
    return str(items["first"])
"""
    main = """
from .helper import joined, lookup

class User:
    name: str

def main():
    rows = [User("Ann"), User("Bo")]
    print(joined(rows))
"""
    code, _, why = run(folder, helper=helper, main=main)
    repair = "joined([str(one) for one in rows])"
    assert code == 1 and repair in why, why

    code, said, why = run(folder, helper=helper, main=main.replace("joined(rows)", repair))
    rows = [User("Ann"), User("Bo")]
    assert (code, said) == (0, ", ".join(map(str, rows)) + "\n"), why

    other = main.replace("joined(rows)", 'lookup({"first": rows[0]})')
    code, _, why = run(folder, helper=helper, main=other)
    assert code == 1 and "`lookup` takes what is Shown" in why and "give it text" not in why


def test_imported_shown_checks_optional_values(folder: Path):
    """Checks the type behind None without waiting for Rust to compile it."""
    main = """
from .helper import shown

def describe(value: list[dict[str, int]] | None) -> str:
    return shown(value)

def main():
    print(describe(None))
"""
    code, _, why = run(folder, helper=SHOWN, main=main)
    assert code == 1 and "list[dict[str, int]] | None is not" in why, why
    assert "shown(str(value))" in why


def test_imported_decorators_preserve_their_signature_and_purity(folder: Path):
    common = """def twice(f: (int) -> int) -> (int) -> int:
    return lambda x: f(f(x))


def noisy(f: (int) -> int) -> (int) -> int:
    print("created")
    return f
"""
    main = """from .common import twice as repeat

WRAPPED = 2


def original(x: int) -> int:
    return x + WRAPPED


@repeat
def advance(original: int) -> int:
    return original + 1


@repeat
def more(x: int) -> int:
    return original(x) + WRAPPED


def main():
    print(advance(4), more(4))
"""
    assert run(folder, common=common, main=main) == (0, "6 12\n", "")
    code, _, err = run(folder, common=common, main=main.replace("twice as", "noisy as"))
    assert code != 0 and "runs code while building its wrapper" in err
    other = common.replace("(int) -> int", "(str) -> str")
    code, _, err = run(folder, common=other, main=main)
    assert code != 0 and "must take and return the same function" in err


def test_a_callback_returned_from_another_file_can_be_stored(folder: Path):
    source = """class Handler:
    run: (int) -> int


def adder(n: int) -> (int) -> int:
    return lambda x: x + n
"""
    main = """from .source import Handler, adder


def main():
    operations: dict[str, (int) -> int] = {"add": adder(3)}
    h = Handler(operations["add"])
    print(h.run(4), operations["add"](7))
"""
    assert run(folder, source=source, main=main) == (0, "7 10\n", "")


def test_a_program_of_several_files_runs(folder: Path):
    files = {"shop": SHOP, "kv__store": STORE, "names": NAMES, "main": MAIN}
    assert run(folder, **files) == (0, PRINTED, "")


def test_a_stop_in_another_file_names_that_file(folder: Path):
    more = "def first(xs: list[int]) -> int:\n    return xs[0]\n"
    main = "from .more import first\n\ndef main():\n    print(first([]))\n"
    code, _, said = run(folder, more=more, main=main)
    expected = (
        "Traceback (most recent call last):\n"
        "  main.crn:4, in main\n"
        "  more.crn:2, in first\n"
        "more.crn:2: there is no item 0 in a list of 0\n"
    )
    assert (code, said) == (101, expected)


def test_what_another_file_changes_and_keeps_is_known(folder: Path):
    more = "def add(mutable xs: list[int]):\n    xs.append(1)\n"
    lines = ["a = [0]", "b = {1: a}", "add(a)", "print(b)"]
    main = "from .more import add\n\ndef main():\n    " + "\n    ".join(lines) + "\n"
    code, out, said = run(folder, more=more, main=main)
    if STEPS:
        assert (code, out, said) == (0, "{1: [0, 1]}\n", "")
        return
    assert code == 1
    assert "`a` is also in `b`, and both would change" in said


@pytest.mark.skipif(not STEPS, reason="only by the steps")
def test_what_another_file_gives_back_and_keeps_is_known(folder: Path):
    """An object of the caller is one also when a function of another file hands it around."""
    more = """def same(xs: list[int]) -> list[int]:
    return xs


def keeps(mutable rows: list[list[int]], one: list[int]):
    rows.append(one)


def sizes(xs: list[int]) -> list[int]:
    return [x + 1 for x in xs]
"""
    use = "from .more import keeps, same, sizes\n\n\ndef quiet(base: list[int]):\n"
    use += "    rows: list[list[int]] = []\n    {line}\n\n\ndef main():\n    quiet([1])\n"
    for line in ["same(base).append(9)", "keeps(rows, base)\n    rows[0].append(9)"]:
        code, _, said = run(folder, more=more, main=use.format(line=line))
        assert code == 1
        assert "`base` belongs to the caller, who would see the change" in said, said

    fine = use.format(line="sizes(base).append(len(rows))")
    assert run(folder, more=more, main=fine) == (0, "", "")


READING = """
class Empty(Exception):
    pass

class Reader:
    texts: list[str]

    def number(self, at: int) -> int raise ParseError:
        return int(self.texts[at]) or raise

def number(text: str) -> int raise ParseError:
    return int(text) or raise

def first(texts: list[str]) -> int raise Empty, ParseError:
    if len(texts) == 0:
        raise Empty("no text")
    return number(texts[0]) or raise
"""

READS = """
from .reading import Empty, Reader, first, number

class Closed(Exception):
    pass

def passed(text: str) -> int raise ParseError:
    return number(text) or raise

def both(texts: list[str]) -> int raise Empty, ParseError, Closed:
    if len(texts) > 2:
        raise Closed("too many")
    return first(texts) + Reader(texts).number(0) or raise

def other(text: str) -> int raise Closed:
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

    def load(self, text: str) -> int raise Bad, Empty:
        if not text:
            raise Empty()
        if text == "x":
            raise Bad("x")
        return len(text)
"""

CHILD_RICH = """
from .base import Speaker, Mood, Bad, Empty

class LoudSpeaker(Speaker):
    def load(self, text: str) -> int raise Bad, Empty:
        if text == "boom":
            raise Bad("boom")
        return super().load(text) + 1 or raise
"""

MAIN_RICH = """
from .base import Speaker, Mood, Bad, Empty
from .child import LoudSpeaker

def check(s: any Speaker, text: str) -> int raise Bad, Empty:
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


def test_a_constant_object_of_another_file(folder: Path):
    """Reads a shared object across files and changes only a clone."""
    names = 'class Item:\n    name: str\n    count: int = 2\nFIRST = Item("tea")\n'
    main = (
        "from .names import FIRST, Item\n"
        'SECOND = Item("milk")\n'
        "def main():\n"
        "    own = clone(FIRST)\n"
        "    own.count += 1\n"
        "    print(FIRST.name, FIRST.count, SECOND.name, own.count)\n"
    )
    code, out, said = run(folder, names=names, main=main)
    assert code == 0, said
    assert out.strip() == "tea 2 milk 3"

    code, _, said = run(folder, names=names, main=main + "    FIRST.count = 1\n")
    assert code != 0 and "clone(FIRST)" in said, said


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


def test_inherited_methods_preserve_distinct_spans(folder: Path):
    base = """
class Log:
    rows: list[list[int]]
    count: int = 0

    def push(mutable self, x: int):
        row = self.rows[0]
        row.append(x)
        self.count += 1

class Shop:
    names: list[str]
    sold: list[str]

    def __init__(self):
        self.names = []
        self.sold = []

class Report:
    tag: str = "ok"

    def render(self) -> str:
        def line(name, times):
            return f"{name}: {times}"
        return line(self.tag, 3)
"""
    main = """
from .base import Log, Shop, Report

class Big(Log):
    pass

class Local(Shop):
    def __init__(self):
        super().__init__()

class Full(Report):
    pass

def main():
    b = Big([[1]])
    b.push(5)
    s = Local()
    s.names.append("a")
    s.sold.append("b")
    print(b.rows, b.count)
    print(s.names, s.sold)
    print(Full().render())
"""
    assert run(folder, base=base, main=main) == (0, "[[1, 5]] 1\n['a'] ['b']\nok: 3\n", "")

    explain = subprocess.run(
        [sys.executable, "-m", "carnelian", "explain", "main.crn"],
        cwd=folder,
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    assert explain.returncode == 0, explain.stderr


def test_inherited_method_private_access_is_refused(folder: Path):
    base = """
class Animal:
    _age: int = 1

    def older(self, other: Animal) -> bool:
        return self._age > other._age
"""
    bad_main = """
from .base import Animal

class Dog(Animal):
    pass

def main():
    print(Dog().older(Animal()))
"""
    code, _, said = run(folder, base=base, main=bad_main)
    assert code == 1
    assert "cannot inherit `older` from `Animal` because it accesses `_age`" in said

    ok_main = """
from .base import Animal

class Dog(Animal):
    def older(self, other: Animal) -> bool:
        return False

def main():
    print(Dog().older(Animal()))
"""
    assert run(folder, base=base, main=ok_main) == (0, "False\n", "")


def test_private_middle_ancestor_flattens_without_collision(folder: Path):
    base = """
class _Root:
    def kind(self) -> str:
        return "base-root"

class Mid(_Root):
    pass
"""
    main_same = """
from .base import Mid

class _Root:
    def kind(self) -> str:
        return "main-root"

class Leaf(Mid):
    pass

def main():
    print(Leaf().kind())
"""
    assert run(folder, base=base, main=main_same) == (0, "base-root\n", "")

    main_plain = """
from .base import Mid

class Leaf(Mid):
    pass

def main():
    print(Leaf().kind())
"""
    assert run(folder, base=base, main=main_plain) == (0, "base-root\n", "")


def test_inherited_branch_locals_and_inner_fn_not_shadowed(folder: Path):
    base = """
def total() -> int:
    return 99

class Calc:
    def pick(self, flag: bool, k: int) -> int:
        if flag:
            total = 1
        else:
            total = 2
        def bump(x: int) -> int:
            return total + x
        match k:
            case 0:
                extra = 10
            case _:
                extra = 20
        return bump(extra)
"""
    main = """
from .base import Calc

class Sub(Calc):
    pass

def main():
    print(Sub().pick(True, 0), Sub().pick(False, 1))
"""
    assert run(folder, base=base, main=main) == (0, "11 22\n", "")


def test_three_file_inheritance_preserves_type_aliases_and_distinct(folder: Path):
    file_a = """
type Scores = list[int]
type EventNo = distinct u64

class A:
    def best(self, xs: Scores, n: EventNo) -> int:
        return xs[0] + int(n)
"""
    file_b = """
from .a import A

class B(A):
    pass
"""
    main = """
from .a import EventNo
from .b import B

class C(B):
    pass

def main():
    print(C().best([3, 4], EventNo(5)))
"""
    assert run(folder, a=file_a, b=file_b, main=main) == (0, "8\n", "")


def test_inherited_generic_method_trait_bound(folder: Path):
    base = """
trait Named:
    def label(self) -> str

class Item(Named):
    text: str

    def label(self) -> str:
        return self.text

class Box:
    def show[T: Named](self, x: T) -> str:
        return x.label()
"""
    main = """
from .base import Box, Item

class Sub(Box):
    pass

def main():
    print(Sub().show(Item("hi")))
"""
    assert run(folder, base=base, main=main) == (0, "hi\n", "")


def test_inherited_builtins_not_shadowed_by_subclass_file(folder: Path):
    base = """
class Base:
    a: int
    b: int

    def top(self) -> int:
        return max(self.a, self.b)

    def count(self) -> int:
        total = 0
        for i in range(self.a):
            total += i
        return total

    def doubled(self) -> list[int]:
        return list(map(lambda x: x * 2, range(self.a)))

    def byte(self) -> u8:
        return u8(self.a)
"""
    main = """
from .base import Base

def max(x: int, y: int) -> int:
    return 0

def range(n: int) -> list[int]:
    return [999]

def map(x: int) -> int:
    return 0

class Sub(Base):
    pass

def main():
    s = Sub(3, 7)
    print(s.top(), s.count(), s.doubled(), int(s.byte()))
"""
    assert run(folder, base=base, main=main) == (0, "7 3 [0, 2, 4] 3\n", "")


def test_inherited_method_stop_and_assert_name_parent_file(folder: Path):
    base = """
class Base:
    xs: list[int]
    n: int

    def first(self) -> int:
        return self.xs[0]

    def positive(self):
        assert self.n > 0
"""
    main_stop = """
from .base import Base

class Sub(Base):
    pass

def main():
    print(Sub([], 1).first())
"""
    code, _, said = run(folder, base=base, main=main_stop)
    expected = (
        "Traceback (most recent call last):\n"
        "  main.crn:7, in main\n"
        "  base.crn:6, in Sub.first\n"
        "base.crn:6: there is no item 0 in a list of 0\n"
    )
    assert (code, said) == (101, expected)

    main_assert = """
from .base import Base

class Sub(Base):
    pass

def main():
    Sub([1], 0).positive()
"""
    code, _, said = run(folder, base=base, main=main_assert)
    assert code == 101
    assert "  main.crn:7, in main\n  base.crn:9, in Sub.positive\nbase.crn:9:" in said


def test_inherited_method_with_expanded_step_unpack_and_bind(folder: Path):
    base = """
def n() -> int:
    return 999

class Ops:
    def work(self, xs: list[int]) -> list[int]:
        first, *rest = [0, *xs]
        if (n := len(rest)) > 1:
            return [first, n, *rest[::2]]
        return [first]
"""
    main = """
from .base import Ops

class Sub(Ops):
    pass

def main():
    print(Sub().work([10, 20, 30, 40]))
"""
    assert run(folder, base=base, main=main) == (0, "[0, 4, 10, 30]\n", "")


def test_merged_init_tracks_execution_order_spans(folder: Path):
    base_bad = """
class Base:
    rows: list[list[int]]

    def __init__(self, row: list[int]):
        self.rows = [row]
"""
    main_bad = """
from .base import Base

class Sub(Base):
    size: int

    def __init__(self):
        mine = [1]
        super().__init__(mine)
        self.rows[0].append(5)
        self.size = len(mine)

def main():
    print(Sub().size)
"""
    code, out, said = run(folder, base=base_bad, main=main_bad)
    if STEPS:
        assert (code, out, said) == (0, "2\n", "")
    else:
        assert code == 1
        assert "both would change" in said
        assert "main.crn:9:" in said

    base_mut = """
class Base:
    n: int = 0

    def __init__(self, mutable xs: list[int]):
        xs.append(1)
"""
    main_mut = """
from .base import Base

class Sub(Base):
    size: int

    def __init__(self):
        mine = [0]
        rows = [mine]
        super().__init__(mine)
        self.size = len(rows[0])

def main():
    print(Sub().size)
"""
    code_b, out_b, said_b = run(folder, base=base_mut, main=main_mut)
    if STEPS:
        assert (code_b, out_b, said_b) == (0, "2\n", "")
    else:
        assert code_b == 1
        assert "both would change" in said_b
        assert "(from base.crn:5)" in said_b

    base_ok = """
class Base:
    rows: list[list[int]]

    def __init__(self):
        first = [1]
        self.rows = [first]
"""
    main_ok = """
from .base import Base

class Sub(Base):
    size: int

    def __init__(self):
        super().__init__()
        self.rows[0].append(2)
        self.size = len(self.rows[0])

def main():
    print(Sub().size)
"""
    assert run(folder, base=base_ok, main=main_ok) == (0, "2\n", "")


def test_inherited_builtins_in_defaults_isinstance_generics_and_set_update(folder: Path):
    base = """
trait Named:
    def label(self) -> str

class Tag(Named):
    text: str

    def label(self) -> str:
        return self.text

def first[T](xs: list[T], fallback: T) -> T:
    return xs[0] if len(xs) > 0 else fallback

class Base:
    seen: set[str] = set()

    def shown(mutable self, text: str | None) -> str:
        self.seen.update(set())
        top = first[int]([4], 0)
        if isinstance(text, str):
            return f"{text.upper()}:{top}"
        return f"none:{top}"

    def is_tag(self, one: any Named) -> bool:
        return isinstance(one, Tag)
"""
    main = """
from .base import Base, Tag

class Sub(Base):
    tag: str = ""

def main():
    s = Sub()
    print(s.shown("a"), s.shown(None), s.is_tag(Tag("x")))
"""
    assert run(folder, base=base, main=main) == (0, "A:4 none:4 True\n", "")


def test_cross_folder_inherited_match_and_enum_alias(folder: Path):
    shapes = """
enum Shape:
    Dot
    Box

type S = Shape

class Base:
    shape: Shape = Shape.Dot

    def label(self) -> str:
        match self.shape:
            case Shape.Dot:
                return "dot"
            case Shape.Box:
                return "box"

    def alias_label(self) -> str:
        match self.shape:
            case S.Dot:
                return "s-dot"
            case S.Box:
                return "s-box"
"""
    sub_main = """
from ..shapes import Base, Shape

class Sub(Base):
    pass

def main():
    s = Sub(Shape.Box)
    print(Sub().label(), s.label(), Sub().alias_label(), s.alias_label())
"""
    (folder / "shapes.crn").write_text(shapes.lstrip(), encoding="utf-8")
    pets = folder / "pets"
    pets.mkdir()
    (pets / "main.crn").write_text(sub_main.lstrip(), encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", "pets/main.crn"],
        cwd=folder,
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    assert (ran.returncode, ran.stdout, ran.stderr) == (0, "dot box s-dot s-box\n", "")


def test_inlined_init_isolates_unpack_match_inner_fn_lambda_and_comp_names(folder: Path):
    main = """
class Base:
    size: int
    doubled: list[int]

    def __init__(self, pair: tuple[int, int]):
        low, high = pair
        first, *rest = [low, high, 9]
        match high:
            case n:
                span = n - first
        def bump(v: int) -> int:
            return v + span + len(rest)
        if (w := high) > 0:
            shifted = [x + w for x in [low, high]]
        else:
            shifted = []
        self.doubled = list(map(lambda x: x * 2, shifted))
        self.size = bump(0)

class Sub(Base):
    low: int

    def __init__(self):
        low = 7
        span = 100
        w = 50
        rest = [1]
        super().__init__((1, 3))
        self.low = low + span + w + len(rest)

def main():
    s = Sub()
    print(s.low, s.size, s.doubled)
"""
    assert run(folder, main=main) == (0, "158 4 [8, 12]\n", "")


def test_inherited_method_calling_super_private_method(folder: Path):
    base = """
class Base:
    def _line(self) -> str:
        return "a"

class Mid(Base):
    def line(self) -> str:
        return super()._line()
"""
    main = """
from .base import Mid

class Leaf(Mid):
    tag: str = ""

def main():
    print(Leaf().line())
"""
    assert run(folder, base=base, main=main) == (0, "a\n", "")


def test_private_field_behind_any_allowed_in_own_file_refused_elsewhere_with_repair(folder: Path):
    own = """
class Shape:
    _n: int = 3

    def _code(self) -> int:
        return self._n * 2

def show(one: any Shape):
    print(one._n, one._code())

def main():
    show(Shape())
"""
    assert run(folder, main=own) == (0, "3 6\n", "")

    base = "class Shape:\n    _n: int = 3\n"
    far = (
        "from .base import Shape\n\n"
        "def show(one: any Shape):\n"
        "    print(one._n)\n\n"
        "def main():\n"
        "    show(Shape())\n"
    )
    code, _, said = run(folder, base=base, main=far)
    assert code == 1
    assert "`_n` stays in its file, because it begins with `_`" in said
    assert "show it to other files" in said


def test_explain_names_other_file_in_merged_init(folder: Path):
    base = """
class Base:
    items: list[str]

    def __init__(self, first: str):
        self.items = [first]
"""
    main = """
from .base import Base

class Sub(Base):
    saved: int

    def __init__(self):
        label = "hi" + "!"
        super().__init__(label)
        self.saved = len(label)

def main():
    s = Sub()
    print(s.items, s.saved)
"""
    assert run(folder, base=base, main=main) == (0, "['hi!'] 3\n", "")
    explain = subprocess.run(
        [sys.executable, "-m", "carnelian", "explain", "main.crn"],
        cwd=folder,
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    assert explain.returncode == 0, explain.stderr
    assert "base.crn:5:" in explain.stdout
    if not STEPS:
        assert "main.crn:9 needs `label` again" in explain.stdout


def test_class_and_enum_constants_across_files(folder: Path):
    base = """
class Shop:
    LIMIT = 10
    TAGS = ["a", "b"]
    _SECRET = 99
    name: str

    def limit(self) -> int:
        return self.LIMIT

enum Color:
    LIMIT = 3
    _HIDDEN = 7
    Red
    Green
"""
    main = """
from .base import Shop, Color

class SmallShop(Shop):
    LIMIT = 4

class PlainShop(Shop):
    pass

def main():
    s = Shop("a")
    small = SmallShop("b")
    plain = PlainShop("c")
    print(Shop.LIMIT, s.LIMIT, Shop.TAGS, SmallShop.LIMIT, small.limit())
    print(PlainShop.LIMIT, plain.TAGS)
    print(Color.LIMIT, Color.Red.LIMIT, Color.Red == Color.Green)
"""
    assert run(folder, base=base, main=main) == (
        0,
        "10 10 ['a', 'b'] 4 4\n10 ['a', 'b']\n3 3 False\n",
        "",
    )

    for bad_line, name in [
        ("print(Shop._SECRET)", "_SECRET"),
        ("print(Shop('a')._SECRET)", "_SECRET"),
        ("print(Color._HIDDEN)", "_HIDDEN"),
    ]:
        bad = f"from .base import Shop, Color\n\ndef main():\n    {bad_line}\n"
        code, _, said = run(folder, base=base, main=bad)
        assert code == 1
        assert f"`{name}` stays in its file, because it begins with `_`" in said


def test_static_and_class_methods_across_files(folder: Path):
    base = """
class User:
    PREFIX = "user:"
    name: str

    @staticmethod
    def is_valid(text: str) -> bool:
        return len(text) > 0

    @staticmethod
    def _secret() -> int:
        return 1

    @classmethod
    def parse(cls, text: str) -> User:
        return cls(text.removeprefix(cls.PREFIX))

enum Color:
    Red
    Green

    @classmethod
    def primary(cls) -> Color:
        return cls.Red
"""
    main = """
from .base import User, Color

class Admin(User):
    PREFIX = "admin:"

def main():
    u = User.parse("user:ann")
    a = Admin.parse("admin:root")
    print(u.name, a.name, User.is_valid("ok"), Admin.is_valid(""), Color.primary())
"""
    assert run(folder, base=base, main=main) == (0, "ann root True False Color.Red\n", "")

    bad = "from .base import User\n\ndef main():\n    print(User._secret())\n"
    code, _, said = run(folder, base=base, main=bad)
    assert code == 1
    assert "`_secret` stays in its file, because it begins with `_`" in said


def test_recursive_class_across_files_and_inheritance(folder: Path):
    nodes = """
class Node:
    value: int
    next: Node | None = None

    def append_end(mutable self, value: int):
        if self.next is None:
            self.next = Node(value)
        else:
            self.next.append_end(value)
"""
    main = """
from .nodes import Node

class LabelNode(Node):
    label: str = ""

def total(head: Node | None) -> int:
    out = 0
    cur = head
    while cur is not None:
        out += cur.value
        cur = cur.next
    return out

def peek(one: any Node) -> int:
    if one.next is not None:
        return one.next.value
    return -1

def main():
    head = Node(1)
    head.append_end(2)
    head.append_end(3)
    print(total(head), peek(LabelNode(10, Node(20), "x")))
"""
    assert run(folder, nodes=nodes, main=main) == (0, "6 20\n", "")


def test_cross_file_traceback_names_inherited_origin(folder: Path):
    """Inherited methods report their defining file and line in tracebacks."""
    base = """class Base:
    def check(self, xs: list[int]) -> int:
        return xs[3] + 1
"""
    sub = """from .base import Base

class Child(Base):
    def run(self, xs: list[int]) -> int:
        return self.check(xs) + 1
"""
    main = """from .sub import Child

def main():
    print(Child().run([1]))
"""
    code, out, err = run(folder, base=base, sub=sub, main=main)
    assert (code, out) == (101, "")
    assert err == (
        "Traceback (most recent call last):\n"
        "  main.crn:4, in main\n"
        "  sub.crn:5, in Child.run\n"
        "  base.crn:3, in Child.check\n"
        "base.crn:3: there is no item 3 in a list of 1\n"
    )


def test_rust_keyword_module_and_folder_names(folder: Path):
    """Files and folders named after Rust keywords import cleanly; `super` is refused."""
    main = """from .type import Widget, Copy
from .crate.fn import build

def main():
    print(Widget(3), Copy(5), build(4))
"""
    files = {
        "type": "class Widget:\n    n: int\n\ntype Copy = distinct int\n",
        "crate__fn": "def build(x: int) -> int:\n    return x * 2\n",
        "main": main,
    }
    assert run(folder, **files) == (0, "Widget(n=3) 5 8\n", "")

    bad = "from .super import one\n\ndef main():\n    print(one())\n"
    code, _, err = run(folder, super="def one() -> int:\n    return 1\n", main=bad)
    assert code == 1 and "cannot be the name of a module" in err, err


def test_cross_file_repr_with_private_fields_and_stdlib(folder: Path):
    """Classes in other files and stdlib print identically even with private fields."""
    leaf = """class _Tag:
    code: int

class Leaf:
    label: str
    _tag: _Tag
    _raw: bytes

    def __init__(self, label: str):
        self.label = label
        self._tag = _Tag(7)
        self._raw = b"hi"
"""
    model = """from .leaf import Leaf

class User:
    name: str
    _secret: str
    _leaf: Leaf

    def __init__(self, name: str):
        self.name = name
        self._secret = "tok"
        self._leaf = Leaf("ok")

class Box[T]:
    value: T
    _hidden: list[T] = []
"""
    main = """from .model import Box, User
from std.collections import Counter, Deque, Heap
from std.datetime import Date, TimeDelta
from std.time import Duration
from std.uuid import parse_uuid

class Local:
    n: int

class BadUser(Exception):
    user: User

def fail_user() raise BadUser:
    raise BadUser(User("Bo"))

def pick(flag: bool) -> User | int:
    if flag:
        return User("Ada")
    return 1

def main():
    u = User("Ada")
    print(u)
    assert u == User("Ada")
    print(pick(True), pick(False))
    try:
        fail_user()
    except BadUser as err:
        print(err)
    print(Box(Local(3)))
    h: Heap[int] = Heap([3, 1])
    q: Deque[str] = Deque(["a"])
    c: Counter[str] = Counter(["x", "x"])
    print(h, q, c)
    print([Date(2024, 2, 29)], [TimeDelta(days=1)], [Duration(500)])
    print([parse_uuid("550e8400-e29b-41d4-a716-446655440000") or stop])
"""
    expected = (
        "User(name='Ada', _secret='tok', _leaf=Leaf(label='ok', _tag=_Tag(code=7), _raw=b'hi'))\n"
        "User(name='Ada', _secret='tok', _leaf=Leaf(label='ok', _tag=_Tag(code=7), _raw=b'hi')) 1\n"
        "BadUser(user=User(name='Bo', _secret='tok', "
        "_leaf=Leaf(label='ok', _tag=_Tag(code=7), _raw=b'hi')))\n"
        "Box(value=Local(n=3), _hidden=[])\n"
        "Heap(_items=[1, 3]) Deque(_front=[], _back=['a']) Counter(_counts={'x': 2})\n"
        "[Date(year=2024, month=2, day=29)] "
        "[TimeDelta(days=1, seconds=0, microseconds=0)] [500ns]\n"
        "[Uuid('550e8400-e29b-41d4-a716-446655440000')]\n"
    )
    assert run(folder, leaf=leaf, model=model, main=main) == (0, expected, "")
