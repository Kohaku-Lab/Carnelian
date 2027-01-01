"""`carnelian.allow_imports()`: Python imports `.crn` files, each time in a new process."""

import subprocess
import sys
import tempfile
from collections.abc import Iterator
from pathlib import Path

import pytest

PRICE = '''
"""What things cost."""

export Price, total to python

class Price:
    cents: int

def total(prices: list[Price]) -> int:
    return sum([one.cents for one in prices])
'''

SHOP = """
from .price import Price

export cheapest, NoPrice, counted to python

class NoPrice(Exception):
    shop: str

def cheapest(prices: list[Price]) -> Price raise NoPrice:
    if not prices:
        raise NoPrice("corner")
    return sorted(prices, key=lambda one: one.cents)[0]

def counted(words: list[str]) -> dict[str, int]:
    counts: dict[str, int] = {}
    for word in words:
        counts[word] = counts.get(word, 0) + 1
    return counts
"""

INNER = """
from ..price import Price

export none to python

def none() -> list[Price]:
    return []
"""


@pytest.fixture
def folder() -> Iterator[Path]:
    """An empty folder."""
    with tempfile.TemporaryDirectory() as folder:
        yield Path(folder).resolve()


def write(folder: Path, **files: str):
    """Writes `.crn` files. `__` stands for a folder."""
    for name, text in files.items():
        path = folder / f"{name.replace('__', '/')}.crn"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")


def python(folder: Path, program: str) -> subprocess.CompletedProcess[str]:
    """Runs a program that may import `.crn` files."""
    text = f"import carnelian\ncarnelian.allow_imports()\n{program}"
    command = [sys.executable, "-c", text]
    return subprocess.run(command, cwd=folder, capture_output=True, encoding="utf-8", check=False)


def said(folder: Path, program: str) -> tuple[str, str]:
    """What a program prints, and what it says beside that."""
    ran = python(folder, program)
    assert ran.returncode == 0, ran.stderr
    return ran.stdout.strip(), ran.stderr


def test_a_decorated_function_keeps_its_signature_in_python(folder: Path):
    source = '''export advance to python


def twice(f: (int) -> int) -> (int) -> int:
    return lambda x: f(f(x))


@twice
def advance(x: int = 3) -> int:
    """Advance a number."""
    return x + 1
'''
    write(folder, steps=source)
    program = """from steps import advance
print(advance(), advance(x=7), advance.__doc__)
"""
    assert said(folder, program)[0] == "5 9 Advance a number."


def test_a_file_is_built_when_it_changed_and_only_then(folder: Path):
    write(folder, answer="export find to python\n\ndef find() -> int:\n    return 41\n")
    program = "import answer; print(answer.find())"
    out, err = said(folder, program)
    assert out == "41" and err == "carnelian: compiling answer.crn\n"
    assert said(folder, program) == ("41", "")

    write(folder, answer="export find to python\n\ndef find() -> int:\n    return 42\n")
    out, err = said(folder, program)
    assert out == "42" and "compiling" in err


def test_a_module_that_only_raises_io_errors(folder: Path, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setenv("RUSTFLAGS", "-D warnings")
    source = """export read to python

def read(path: str) -> str raise IoError:
    return read_text(path) or raise
"""
    write(folder, reader=source)
    program = """import reader
try:
    reader.read('missing.txt')
except OSError:
    print('missing')
"""
    assert said(folder, program)[0] == "missing"


def test_standard_errors_keep_their_fields_and_causes(folder: Path):
    """Standard library errors use Python exceptions without an export of their own."""
    source = """from .problem import BadInput
from std.csv import CsvError as BadRow, parse_csv
from std.http import HttpError
from std.json import JsonError, parse
from std.process import ProcessError, TimeoutError

export Page, read_pages, fail, wrapped, load to python


class Page:
    name: str


def read_pages(path: str) -> list[Page] raise IoError, BadRow:
    return parse_csv[Page](read_text(path) or raise) or raise


def fail(code: int) raise HttpError, ProcessError, TimeoutError:
    if code == 0:
        raise TimeoutError(["greet"], 0.5)
    if code == 1:
        raise ProcessError(1, b"failed")
    raise HttpError("https://example.test: 503", code, False)


def wrapped() raise BadRow:
    parse("[1,]") or raise BadRow(2, 3, "bad JSON", "pages.csv")


def load() raise BadInput:
    wrapped() or raise BadInput("bad data")
"""
    problem = "export BadInput to python\n\nclass BadInput(Exception):\n    message: str\n"
    write(folder, pages=source, problem=problem)
    (folder / "pages.csv").write_text("wrong\nabc\n", encoding="utf-8")
    program = """import pages
from problem import BadInput

assert not hasattr(pages, "BadRow") and not hasattr(pages, "CsvError")
try:
    pages.read_pages("pages.csv")
except ValueError as exc:
    print(exc.line, exc.column, exc.message in str(exc))
try:
    pages.load()
except BadInput as error:
    exc = error.__cause__
    assert type(exc) is ValueError
    print(exc)
    cause = exc.__cause__
    print(type(cause).__name__, cause.line, cause.column)
try:
    pages.fail(503)
except OSError as exc:
    print(exc, exc.status, exc.timed_out)
try:
    pages.fail(1)
except OSError as exc:
    print(exc.code, exc.stderr)
try:
    pages.fail(0)
except TimeoutError as exc:
    print(exc.command, exc.timeout)
"""
    assert said(folder, program)[0].splitlines() == [
        "1 1 True",
        "pages.csv: line 2, column 3: bad JSON",
        "ValueError 1 4",
        "https://example.test: 503 503 False",
        "1 b'failed'",
        "['greet'] 0.5",
    ]


def test_a_class_is_the_same_for_every_file(folder: Path):
    write(folder, price=PRICE, shop=SHOP)
    program = """
import price
from shop import NoPrice, cheapest, counted

print(price.__doc__, price.total([price.Price(3), price.Price(4)]))
print(cheapest([price.Price(3), price.Price(2)]), type(cheapest([price.Price(1)])) is price.Price)
print(counted(["b", "a", "b"]))
try:
    cheapest([])
except NoPrice as error:
    print(error.shop)
"""
    out, err = said(folder, program)
    assert out.splitlines() == [
        "What things cost. 7",
        "Price(cents=2) True",
        "{'b': 2, 'a': 1}",
        "corner",
    ]

    # Either way around it is the same library.
    assert "price.crn, shop.crn" in err
    assert said(folder, "import shop, price; print(price.total([]))") == ("0", "")


def test_a_package_has_them_in_its_folders(folder: Path):
    write(folder, corner__price=PRICE, corner__inner__shop=INNER)
    (folder / "corner" / "__init__.py").write_text("from .price import Price\n", encoding="utf-8")
    program = "from corner.inner.shop import none; import corner; print(none(), corner.Price(1))"
    assert said(folder, program)[0] == "[] Price(cents=1)"


def test_what_python_knows_comes_first(folder: Path):
    write(folder, shop="this is nothing")
    (folder / "shop.py").write_text("name = 'python'\n", encoding="utf-8")
    assert said(folder, "import shop; print(shop.name)") == ("python", "")
    assert "No module named 'nothing'" in python(folder, "import nothing").stderr


def test_a_mistake_is_an_import_error_with_its_repairs(folder: Path):
    write(
        folder,
        shop="export size to python\n\ndef size(names: list[str]) -> int:\n    return len(nmaes)\n",
    )
    program = """
try:
    import shop
except ImportError as error:
    print(error.name, error.path.endswith("shop.crn"))
    print(error)
"""
    out, _ = said(folder, program)
    assert out.startswith("shop True\n")
    assert "shop.crn:4:16: name: there is no `nmaes` here" in out
    assert "the nearest name: names" in out


def test_a_file_that_nobody_needs_may_be_wrong(folder: Path):
    write(folder, price=PRICE, shop=SHOP.replace("sorted(", "srted("), other="def (")
    assert said(folder, "import price; print(price.total([]))")[0] == "0"

    wrong = python(folder, "import shop")
    assert wrong.returncode == 1 and "srted" in wrong.stderr


# Each of these is right by itself. What `page` asks of all kinds of a widget is what a button
# cannot do, and this is seen once both are read.
WIDGETS = """from .price import Price

class Widget:
    price: Price
"""

BUTTONS = """from .widgets import Widget

export NoButton, press to python

class NoButton(Exception):
    pass

class Button(Widget):
    on_click: () = lambda: print("clicked")

def press(n: int) raise NoButton:
    raise NoButton("none")
"""

PAGE = """from .buttons import Button
from .widgets import Widget

def same(one: any Widget, other: any Widget) -> bool:
    return one == other
"""

LATE = """from .buttons import NoButton, press

export late to python

def late() -> str:
    try:
        press(1)
    except NoButton:
        return "late"
    return ""
"""

LATER = """from .late import late

export later to python

def later() -> str:
    return late() + "r"
"""


@pytest.mark.parametrize(
    "more",
    [{}, {"late": LATE}, {"late": LATE, "later": LATER}],
    ids=["alone", "used", "used_twice"],
)
def test_what_uses_a_file_that_is_left_out_is_left_out_too(folder: Path, more: dict[str, str]):
    write(folder, price=PRICE, widgets=WIDGETS, buttons=BUTTONS, page=PAGE, **more)
    assert said(folder, "import price; print(price.total([]))")[0] == "0"

    for name in more:
        wrong = python(folder, f"import {name}")
        assert wrong.returncode == 1 and "`on_click` cannot be compared" in wrong.stderr
        assert "E0433" not in wrong.stderr


ANIMALS = """
class Animal:
    name: str
    tags: list[str] = []

    def all_tags(self) -> list[str]:
        return ["new"]
"""

# What it gives others have, too. That is wrong where somebody changes what the class above gives.
DOGS = """
from .animals import Animal

class Dog(Animal):
    def all_tags(self) -> list[str]:
        return self.tags
"""

TAGGED = """
from .animals import Animal

def tagged(one: Animal):
    tags = one.all_tags()
    tags.append("x")
"""

TOP = """
from .animals import Animal

export top to python

def top() -> str:
    return Animal("a").name
"""

EVERY = """
from .dogs import Dog
from .tagged import tagged

export every to python

def every() -> int:
    tagged(Dog("a"))
    return 1
"""


def test_a_class_below_that_nobody_needs_may_give_more(folder: Path):
    """This is found once all files are read, and the same rule holds."""
    write(folder, animals=ANIMALS, dogs=DOGS, tagged=TAGGED, top=TOP, every=EVERY)
    assert said(folder, "import top; print(top.top())")[0] == "a"

    wrong = python(folder, "import every")
    assert wrong.returncode == 1
    assert "`all_tags` gives something that others have" in wrong.stderr


def test_a_file_without_an_export_says_how(folder: Path):
    write(folder, shop="def size() -> int:\n    return 3\n")
    ran = python(folder, "import shop")
    assert ran.returncode == 1
    assert "shop.crn has nothing for Python; a line such as `export name to python`" in ran.stderr


def test_a_crate_comes_along(folder: Path):
    words = """
from rust.regex import Regex

export has_number to python

def has_number(text: str) -> bool:
    return (Regex(r"\\d") or stop).is_match(text)
"""
    write(folder, words=words)
    program = "from words import has_number; print(has_number('a 1'), has_number('a'))"
    assert said(folder, program)[0] == "True False"


def test_std_hashlib_is_available_to_python(folder: Path):
    """Checks that Python imports select the hashlib feature."""
    write(
        folder,
        answer="""
from std.hashlib import sha256

export digest to python

def digest(data: bytes) -> bytes:
    return sha256(data).digest()
""",
    )
    assert said(folder, "from answer import digest; print(digest(b'abc').hex())")[0] == (
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    )


def test_many_programs_import_the_same_at_once(folder: Path):
    write(folder, price=PRICE, shop=SHOP)
    text = "import carnelian\ncarnelian.allow_imports()\nimport shop\nprint(shop.counted(['a']))"
    command = [sys.executable, "-c", text]
    all = [
        subprocess.Popen(command, cwd=folder, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        for _ in range(4)
    ]
    ends = [(*one.communicate(), one.returncode) for one in all]
    assert [out.strip() for out, _, _ in ends] == [b"{'a': 1}"] * 4, ends
    assert sum(b"compiling" in err for _, err, _ in ends) == 1


def test_stop_in_imported_file_shows_carnelian_traceback(folder: Path):
    """Multi-frame stops in imported `.crn` files append Carnelian frames to RuntimeError."""
    write(
        folder,
        leaf="def pick(xs: list[int]) -> int:\n    return xs[3] + 1\n",
        shop="""from .leaf import pick

export Shop, direct to python

class Shop:
    def charge(self, xs: list[int]) -> int:
        return pick(xs) + 1

def direct(xs: list[int]) -> int:
    return xs[3]
""",
    )
    program = """
import shop

try:
    shop.direct([1])
except RuntimeError as err:
    print("SINGLE:" + str(err))

try:
    shop.Shop().charge([1])
except RuntimeError as err:
    print("MULTI:" + str(err))
"""
    out, _ = said(folder, program)
    lines = out.splitlines()
    assert len(lines) >= 3, out
    assert lines[0].startswith("SINGLE:") and lines[0].endswith(
        "shop.crn:10: there is no item 3 in a list of 1"
    )
    assert lines[1].startswith("MULTI:") and lines[1].endswith(
        "leaf.crn:2: there is no item 3 in a list of 1"
    )
    assert lines[2].endswith("shop.crn:7, in Shop.charge")
    assert all("program::" not in line and "crn::" not in line for line in lines)


def test_exported_rust_keyword_fields_keep_python_names_and_refuse_fixed_params(folder: Path):
    """Rust-keyword fields keep their Python names; fixed Rust words are refused as params."""
    write(
        folder,
        names="""export Bag, Choice, FieldErr, fail_err, pick to python

class Bag:
    crate: int
    type: int
    fn: int

    def __init__(self, first: int, type: int, fn: int):
        self.crate = first
        self.type = type
        self.fn = fn

enum Choice:
    One(type: int, fn: int)

class FieldErr(Exception):
    crate: int
    note: str

def fail_err() raise FieldErr:
    raise FieldErr(9, "none")

def pick(type: int = 4, fn: int = 5) -> int:
    return type * 10 + fn
""",
        bad="export bad to python\n\ndef bad(crate: int) -> int:\n    return crate\n",
    )
    program = """
import names

bag = names.Bag(1, type=2, fn=3)
print(bag.crate, bag.type, bag.fn, repr(bag))
bag.crate = 9
bag.type = 8
print(bag.crate, bag.type)

choice = names.Choice.One(type=5, fn=6)
print(choice.type, choice.fn, repr(choice))
print(names.pick(type=2, fn=3), names.pick())

try:
    names.fail_err()
except names.FieldErr as err:
    print("ERR:" + str(err))

try:
    import bad
except ImportError as err:
    print("BAD:" + str("`crate` cannot be the name of a parameter for Python" in str(err)))
"""
    out, _ = said(folder, program)
    assert out == (
        "1 2 3 Bag(crate=1, type=2, fn=3)\n"
        "9 8\n"
        "5 6 Choice.One(type=5, fn=6)\n"
        "23 45\n"
        "ERR:FieldErr(crate=9, note='none')\n"
        "BAD:True"
    )


def test_what_lets_go_of_the_gil_uses_other_files(folder: Path):
    """A copy inside of a module of its own finds the constants and types of other files."""
    write(
        folder,
        limits="""export Wrong to python

type Code = distinct int

MOST = 3


class Wrong(Exception):
    text: str
""",
        inner__sums="""from ..limits import Code, MOST, Wrong

export sums, checked, first to python


def sums(rows: list[tuple[str, int]]) -> dict[str, int]:
    out: dict[str, int] = {}
    for name, n in rows:
        out[name] = min(out.get(name, 0) + n, MOST)
    return out


def first(codes: list[Code]) -> list[Code]:
    return [code for code in codes if int(code) < MOST]


def checked(text: str) -> int raise ParseError, Wrong:
    if text == "":
        raise Wrong("super::nothing")
    return int(text) or raise
""",
    )
    program = """
from inner import sums
print(sums.sums([("a", 1), ("a", 9), ("b", 2)]), sums.first([1, 5, 2]), sums.checked("4"))
"""
    assert said(folder, program)[0] == "{'a': 3, 'b': 2} [1, 2] 4"


def test_what_stays_with_the_gil_stands_beside_what_lets_go(folder: Path):
    """A function that lets go of it is no reason to refuse another one that uses classes."""
    write(
        folder,
        ledger="""export totals, books to python


class Unknown(Exception):
    name: str


class Refused(Exception):
    name: str


class Ledger:
    lines: list[str] = []

    def move(mutable self, name: str) raise Unknown, Refused:
        if name == "a":
            raise Unknown(name)
        if name == "b":
            raise Refused(name)
        self.lines.append(name)


def books(names: list[str]) -> list[str]:
    ledger = Ledger()
    for name in names:
        try:
            ledger.move(name)
        except Unknown as error:
            ledger.lines.append(f"nobody is {error.name}")
        except Refused as error:
            ledger.lines.append(f"refused {error.name}")
    return ledger.lines


def totals(rows: list[int]) -> int:
    sum = 0
    for one in rows:
        sum += one
    return sum
""",
    )
    program = """
import ledger

print(ledger.totals([1, 2, 3]), ledger.books(["x", "a", "b"]))
"""
    assert said(folder, program)[0] == "6 ['x', 'nobody is a', 'refused b']"
