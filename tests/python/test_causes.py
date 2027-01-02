"""What caused an error, as Python has it, where no single file knows all the classes."""

import shutil
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

import pytest
from crates import (
    EXTENSION,
    MANIFEST,
    ROOT,
    TARGET,
    build_extension,
    environment,
    into_target,
    load_extension,
    renew,
    to_rust,
)
from test_family_files import write

BASE = """export Bad, Kept to python


class Bad(ValueError):
    pass


class Kept(Exception):
    code: int
"""

OTHER = """export Mine, Below to python


class Mine(Exception):
    n: int


class Below(Mine):
    k: str


def fails(n: int) raise Mine:
    if n == 0:
        raise Mine(1)
    raise Below(2, "b")
"""

# It gives nothing to Python, and is the only one that knows the errors of the language it got.
MIDDLE = """from std.json import JsonError, parse_json
from .base import Bad
from .deep.other import Mine, fails


def parsed(s: str) -> int raise Bad:
    try:
        return int(s)
    except ParseError as e:
        raise Bad("no count") from e


def json(s: str) -> int raise Bad:
    try:
        return parse_json[int](s)
    except JsonError as e:
        raise Bad("no json") from e


def given(n: int) raise Bad:
    try:
        fails(n)
    except Mine as e:
        raise Bad("given") from e
"""

TOP = """from .base import Bad, Kept
from .middle import given, json, parsed

export one, two, three, four, file, both to python


def one(s: str) -> int raise Bad:
    return parsed(s) or raise


def two(s: str) -> int raise Bad:
    return json(s) or raise


def three(n: int) raise Bad:
    given(n) or raise


def four(n: int) raise Kept:
    try:
        given(n)
    except Bad as e:
        raise Kept(7) from e


def file(path: str) -> str raise Kept:
    return read_text(path) or raise Kept(8)


def both(s: str) raise Kept, Bad:
    try:
        parsed(s)
    except Bad as e:
        if s == "a":
            raise
        raise Kept(9) from e
"""

USE = """import pickle

import carnelian

carnelian.allow_imports()
import base
import top
from deep import other


def chain(error):
    while error is not None:
        yield f"{type(error).__name__} {error}"
        error = error.__cause__


calls = [(top.one, "x"), (top.two, "x"), (top.three, 0), (top.three, 1)]
for call, given in [*calls, (top.four, 1), (top.both, "a"), (top.both, "b")]:
    try:
        call(given)
    except (base.Bad, base.Kept) as error:
        print(" < ".join(chain(error)))
        # Python keeps no cause there.
        assert pickle.loads(pickle.dumps(error)).__cause__ is None

try:
    top.three(1)
except ValueError as error:
    print(isinstance(error.__cause__, other.Mine), error.__cause__.n, error.__cause__.k)
try:
    top.file("nothing")
except base.Kept as error:
    print(type(error.__cause__).__name__)
"""


def used(folder: Path, program: str) -> list[str]:
    """What a program of Python prints."""
    (folder / "use.py").write_text(program, encoding="utf-8")
    command = [sys.executable, "use.py"]
    ran = subprocess.run(command, cwd=folder, capture_output=True, encoding="utf-8", check=False)
    assert ran.returncode == 0, ran.stderr
    return ran.stdout.splitlines()


def test_a_cause_keeps_its_class_from_any_file(tmp_path: Path):
    """The exception comes from one file, its cause from another one, and the call from a third."""
    (tmp_path / "deep").mkdir()
    write(tmp_path, {"base": BASE, "deep/other": OTHER, "middle": MIDDLE, "top": TOP})
    assert used(tmp_path, USE) == [
        'Bad no count < ValueError "x" is no int',
        "Bad no json < ValueError line 1, column 1: a value is missing",
        "Bad given < Mine Mine(n=1)",
        "Bad given < Below Below(n=2, k='b')",
        "Kept Kept(code=7) < Bad given < Below Below(n=2, k='b')",
        'Bad no count < ValueError "a" is no int',
        'Kept Kept(code=9) < Bad no count < ValueError "b" is no int',
        "True 2 b",
        "FileNotFoundError",
    ]


# The errors are values here, and not made where they become a cause.
SAVED = """from std.json import JsonError, parse_json
from .base import Bad
from .deep.other import Mine, fails


def attach(cause: Mine) raise Bad:
    problem = Bad("attached")
    raise problem from cause


def attached(n: int) raise Bad:
    try:
        fails(n)
    except Mine as e:
        attach(e) or raise


def replaced(s: str) raise Bad:
    try:
        parse_json[int](s)
    except JsonError as e:
        later = Bad("replaced")
        raise later from e


def cleared(n: int) raise Bad:
    try:
        fails(n)
    except Mine:
        raise Bad("cleared") from None
"""

FROM_SAVED = """from .base import Bad
from .saved import attached, cleared, replaced

export attach, replace, clear to python


def attach(n: int) raise Bad:
    attached(n) or raise


def replace(s: str) raise Bad:
    replaced(s) or raise


def clear(n: int) raise Bad:
    cleared(n) or raise
"""

USE_SAVED = """import carnelian

carnelian.allow_imports()
import base
import from_saved
from deep import other

calls = [(from_saved.attach, 0), (from_saved.attach, 1), (from_saved.replace, "x")]
for call, given in [*calls, (from_saved.clear, 0)]:
    try:
        call(given)
    except base.Bad as error:
        print(error, type(error.__cause__).__name__, isinstance(error.__cause__, other.Mine))
"""


def test_a_cause_that_is_a_value_keeps_its_class(tmp_path: Path):
    """It may have a name of its own, or come to a function as a parameter."""
    (tmp_path / "deep").mkdir()
    files = {"base": BASE, "deep/other": OTHER, "saved": SAVED, "from_saved": FROM_SAVED}
    write(tmp_path, files)
    assert used(tmp_path, USE_SAVED) == [
        "attached Mine True",
        "attached Below True",
        "replaced ValueError False",
        "cleared NoneType False",
    ]


# Each file closes something with an error of its own while another error is under way.
CLOSES = """from .FROM import run_LESS, LESS

export NAME, run_NAME to python


class NAME(Exception):
    def __str__(self) -> str:
        print("text of NAME")
        return "NAME"


class Gate:
    def __enter__(self) -> Gate:
        return self

    def __exit__(mutable self, failed: bool, error: Exception | None) raise NAME:
        raise NAME()


def run_NAME() raise NAME, RAISES:
    with Gate():
        run_LESS() or raise
"""

FIRST = """export A, run_A to python


class A(Exception):
    def __str__(self) -> str:
        print("text of A")
        return "A"


def run_A() raise A:
    raise A()
"""

USE_CLOSES = """import carnelian

carnelian.allow_imports()
import a, b, c, d

try:
    d.run_D()
except d.D as error:
    one, seen = error, []
    while one is not None:
        seen.append(type(one).__name__)
        one = one.__context__
    print(seen)
"""


def test_errors_before_one_are_asked_for_their_text_once(tmp_path: Path):
    """Each of them is from another file."""
    files = {"a": FIRST}
    for name, less, raises in [("B", "A", "A"), ("C", "B", "B, A"), ("D", "C", "C, B, A")]:
        text = CLOSES.replace("NAME", name).replace("LESS", less).replace("RAISES", raises)
        others = "".join(f"from .{one.lower()} import {one}\n" for one in raises.split(", ")[1:])
        files[name.lower()] = others + text.replace("FROM", less.lower())
    write(tmp_path, files)
    said = [f"text of {name}" for name in "DCBA"]
    assert used(tmp_path, USE_CLOSES) == [*said, "['D', 'C', 'B', 'A']"]


# The file that closes with an `IoError` has nothing for Python. The other knows no `ParseError`.
LOW = """class Gate:
    def __enter__(self) -> Gate:
        return self

    def __exit__(mutable self, failed: bool, error: Exception | None) raise IoError:
        with (open("not/there.txt") or raise) as file:
            pass


def go() raise IoError, ParseError:
    with Gate():
        _ = int("nope") or raise
"""

HIGH = """from .low import go

export run to python


def run() raise IoError, ParseError:
    go() or raise
"""

USE_HIGH = """import carnelian

carnelian.allow_imports()
import high

try:
    high.run()
except OSError as error:
    print(type(error).__name__, type(error.__context__).__name__)
"""


def test_an_error_before_one_of_the_system_keeps_its_class(tmp_path: Path):
    """Another file says what became of the number."""
    write(tmp_path, {"low": LOW, "high": HIGH})
    assert used(tmp_path, USE_HIGH) == ["FileNotFoundError ValueError"]


# The error under way is one of the library, and one of the program takes its place.
READ = r"""from std.csv import CsvError, parse_csv
from std.json import JsonError, parse_json

export Gone, run to python


class Gone(Exception):
    pass


class Gate:
    def __enter__(self) -> Gate:
        return self

    def __exit__(mutable self, failed: bool, error: Exception | None) raise Gone:
        raise Gone("closed")


class Row:
    n: int


def run(is_csv: bool) raise Gone, JsonError, CsvError:
    with Gate():
        if is_csv:
            _ = parse_csv[Row]("n\nx") or raise
        _ = parse_json[int]("{") or raise
"""

USE_READ = """import carnelian

carnelian.allow_imports()
import read

for is_csv in (True, False):
    try:
        read.run(is_csv)
    except read.Gone as error:
        print(type(error.__context__).__name__, bool(str(error.__context__)))
"""


def test_an_error_of_the_library_is_kept_while_something_closes(tmp_path: Path):
    """Each module of the library has errors of its own."""
    write(tmp_path, {"read": READ})
    assert used(tmp_path, USE_READ) == ["ValueError True", "ValueError True"]


# Each error is caused by the one before it. Nothing calls itself here.
LONG = """export Link, long to python


class Link(Exception):
    n: int


def wrap(cause: Link, n: int) raise Link:
    raise Link(n) from cause


def long(n: int) raise Link:
    last = Link(0)
    for i in range(1, n):
        try:
            wrap(last, i)
        except Link as e:
            last = e
    raise last
"""

USE_LONG = """import carnelian

carnelian.allow_imports()
import chain

try:
    chain.long(10000)
except chain.Link as error:
    one, seen = error, []
    while one is not None:
        seen.append(one.n)
        one = one.__cause__
    print(seen == list(range(9999, -1, -1)))
    del error
print("goes on")
"""


def test_a_long_chain_of_causes_does_not_end_python(tmp_path: Path):
    """All of it is there, in order."""
    write(tmp_path, {"chain": LONG})
    assert used(tmp_path, USE_LONG) == ["True", "goes on"]


GATE = """from .base import Bad


class Gate:
    fails: bool

    def __enter__(self) -> Gate:
        return self

    def __exit__(mutable self, failed: bool, error: Exception | None) raise Bad:
        if self.fails:
            raise Bad("gate")
"""

CLOSING = """from .base import Bad
from .deep.other import Mine, fails
from .gate import Gate

export closed to python


def closed(n: int) raise Bad, Mine:
    with Gate(True):
        fails(n) or raise
"""

USE_CLOSING = """import carnelian

carnelian.allow_imports()
import base
import closing

for n in range(2):
    try:
        closing.closed(n)
    except base.Bad as error:
        before = error.__context__
        print(error, "|", type(before).__name__, before, "|", error.__cause__, before.__context__)
"""


def test_an_error_under_way_keeps_its_class_from_another_file(tmp_path: Path):
    """What fails while something closes has the earlier error as its context."""
    (tmp_path / "deep").mkdir()
    write(tmp_path, {"base": BASE, "deep/other": OTHER, "gate": GATE, "closing": CLOSING})
    assert used(tmp_path, USE_CLOSING) == [
        "gate | Mine Mine(n=1) | None None",
        "gate | Below Below(n=2, k='b') | None None",
    ]


# It is right by itself. What `page` asks of all kinds of a widget is what it cannot do.
BUTTONS = """from .widgets import Widget

export NoButton to python


class NoButton(Exception):
    pass


class Button(Widget):
    on_click: () = lambda: print("clicked")
"""

# A file that takes something from one that is needed comes along.
WIDGETS = """from .base import Bad


class Widget:
    name: str


def check(one: Widget) raise Bad:
    if one.name == "":
        raise Bad("no name")
"""

PAGE = """from .buttons import Button
from .widgets import Widget


def same(one: any Widget, other: any Widget) -> bool:
    return one == other
"""

# Its classes have the names of what the compiler writes for `Animal`.
DRAFT = """from .base import Bad

export Draft to python


class Draft(Exception):
    pass


class Animal:
    name: str


class Dog(Animal):
    pass


class AnyAnimalKind:
    n: int


class AnimalSelf:
    n: int


def both(one: any Animal) -> str raise Bad:
    if one.name == "":
        raise Bad("no name")
    return one.name
"""

# There is nothing wrong with these, but each needs one that is left out.
LATE = """from .base import Bad
from .buttons import NoButton

export Late, late to python


class Late(Exception):
    pass


def late(n: int) raise Late, Bad:
    try:
        if n == 0:
            raise NoButton("none")
    except NoButton as e:
        raise Late("late") from e
    raise Bad("bad")
"""

LATER = """from .late import Late, late

export later to python


def later() -> str:
    try:
        late(0)
    except Exception as e:
        return e
    return ""
"""

# Only a project of cargo has modules of Rust beside it.
ONLY = """from .base import Bad
from rust.crate.native import twice

export NoButton to python


class NoButton(Exception):
    pass


def doubled(n: int) -> int raise Bad:
    return twice(n)
"""

USE_ONE = """import carnelian

carnelian.allow_imports()
import top

try:
    top.three(1)
except ValueError as error:
    print(type(error.__cause__).__name__, error.__cause__.k)
"""


@pytest.mark.parametrize(
    "more",
    [
        {"widgets": WIDGETS, "buttons": BUTTONS, "page": PAGE},
        {"draft": DRAFT},
        {"widgets": WIDGETS, "buttons": BUTTONS, "page": PAGE, "late": LATE, "later": LATER},
        {"only": ONLY, "late": LATE.replace(".buttons", ".only"), "later": LATER},
    ],
    ids=["asked", "named", "used", "only_in_a_project"],
)
def test_a_file_that_is_left_out_is_not_asked(tmp_path: Path, more: dict[str, str]):
    """A file beside the others has an error, too, and cannot become Rust. Nobody needs it."""
    (tmp_path / "deep").mkdir()
    files = {"base": BASE, "deep/other": OTHER, "middle": MIDDLE, "top": TOP}
    write(tmp_path, files | more)
    assert used(tmp_path, USE_ONE) == ["Below b"]


def test_a_needed_file_says_what_is_wrong_with_it(tmp_path: Path):
    """Nothing is left out that the imported file cannot do without."""
    (tmp_path / "deep").mkdir()
    files = {"base": BASE, "widgets": WIDGETS, "buttons": BUTTONS, "page": PAGE, "late": LATE}
    write(tmp_path, files)
    (tmp_path / "use.py").write_text(USE_ONE.replace("import top", "import late"), encoding="utf-8")
    command = [sys.executable, "use.py"]
    ran = subprocess.run(command, cwd=tmp_path, capture_output=True, encoding="utf-8", check=False)
    assert ran.returncode != 0
    assert "`on_click` cannot be compared" in ran.stderr and "E0433" not in ran.stderr


TOP_TOO = 'include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));\n'
DEEP_TOO = "pub mod deep;\n"
DEEP_MODULE = 'include!(concat!(env!("OUT_DIR"), "/deep/carnelian.rs"));\n'
FILES = {"base": BASE, "deep/other": OTHER, "middle": MIDDLE, "top": TOP}


def in_cargo(folder: Path, files: dict[str, str], library: str, *shown: str):
    """Writes a project of cargo whose `build.rs` makes the Rust. Python gets what is `shown`."""
    name = folder.name
    for file, text in files.items():
        renew(folder / "src" / f"{file}.crn", text)
    if DEEP_TOO in library:
        renew(folder / "src/deep/mod.rs", DEEP_MODULE)
    manifest = MANIFEST.replace("NAME", name) + EXTENSION.format(name=name)
    compiler = f"\n[build-dependencies]\ncarnelian = {{ path = {ROOT.as_posix()!r} }}\n"
    renew(folder / "Cargo.toml", manifest + compiler)
    renew(folder / "build.rs", 'fn main() {\n    carnelian::build("src");\n}\n')

    calls = "".join(f"    {one}::python::add_to(module)?;\n" for one in shown)
    takes = "module: &pyo3::Bound<'_, pyo3::types::PyModule>"
    entry = f"fn {name}({takes}) -> pyo3::PyResult<()> {{\n{calls}    Ok(())\n}}\n"
    marks = '\n#[cfg(feature = "python")]\n#[pyo3::pymodule]\n'
    renew(folder / "src/lib.rs", library + marks + entry)


def cause(call: Callable, *given: object) -> BaseException | None:
    """What caused the error of a call."""
    with pytest.raises(Exception) as found:
        call(*given)
    return found.value.__cause__


@pytest.mark.parametrize("is_ejected", [False, True], ids=["built", "ejected"])
@pytest.mark.parametrize("comes_along", [True, False])
def test_a_project_of_cargo_keeps_the_class_of_a_cause(comes_along: bool, is_ejected: bool):
    """`deep.crn` brings its folder along. Without it the imports lead to what is in there."""
    folder = TARGET / f"causes_{comes_along}_{is_ejected}".lower()
    shutil.rmtree(folder, ignore_errors=True)
    files = FILES | ({"deep": "LIMIT = 3\n"} if comes_along else {})
    library = TOP_TOO + ("" if comes_along else DEEP_TOO)
    in_cargo(folder, files, library, "base", "deep::other", "top")
    if is_ejected:
        command = [sys.executable, "-m", "carnelian", "eject"]
        ran = subprocess.run(
            command, cwd=folder, capture_output=True, encoding="utf-8", check=False
        )
        assert ran.returncode == 0 and not (folder / "build.rs").exists(), ran.stdout + ran.stderr

    causes = load_extension(folder, folder.name)
    assert type(cause(causes.one, "x")) is ValueError
    found = cause(causes.three, 1)
    assert type(found) is causes.Below
    assert str(found) == "Below(n=2, k='b')"


def test_a_folder_does_not_ask_the_one_above():
    """Only the inner one is included. That of `deep.crn` would bring it along, and is not there."""
    folder = TARGET / "causes_inner"
    other = OTHER.replace("Mine, Below to", "Mine, Below, fails to")
    files = FILES | {"deep": "LIMIT = 3\n", "deep/other": other}
    in_cargo(folder, files, DEEP_TOO, "deep::other")
    causes = load_extension(folder, folder.name)
    with pytest.raises(causes.Below, match="k='b'"):
        causes.fails(1)


# Both folders have this, and with it a module of the library and a union.
READS = """from std.json import JsonError, parse_json

export number, name to python


def number(s: str) -> int raise JsonError:
    return parse_json[int](s) or raise


def name(one: int | str) -> str:
    if isinstance(one, int):
        return "number"
    return one
"""
INCLUDED = 'pub mod NAME {\ninclude!(concat!(env!("OUT_DIR"), "/NAME/carnelian.rs"));\n}\n'


@pytest.mark.parametrize("included", [["first"], ["second"], ["first", "second"]], ids="_".join)
def test_folders_share_nothing_with_one_that_is_not_there(included: list[str]):
    """Each can be included without the other one, and both at once."""
    folder = TARGET / f"apart_{'_'.join(included)}"
    shutil.rmtree(folder, ignore_errors=True)
    library = "".join(INCLUDED.replace("NAME", one) for one in included)
    in_cargo(folder, {"first/one": READS, "second/two": READS}, library, *shown_in(included))

    apart = load_extension(folder, folder.name)
    assert (apart.number("3"), apart.name(1), apart.name("x")) == (3, "number", "x")
    with pytest.raises(ValueError):
        apart.number("x")


# Both need the same file below, and no file needs both.
ABOVE_BASE = "from ..common.base import LIMIT\n" + READS.replace(
    "return parse_json[int](s) or raise", "return (parse_json[int](s) or raise) + LIMIT"
)
SHUTS = """

class Shut(Exception):
    pass


class Gate:
    def __enter__(self) -> Gate:
        return self

    def __exit__(mutable self, failed: bool, error: Exception | None) raise Shut:
        raise Shut("shut")


def closed() raise Shut, JsonError:
    with Gate():
        _ = parse_json[int]("{") or raise
"""


@pytest.mark.parametrize("closes", [False, True])
def test_a_file_that_two_folders_need_does_not_join_them(closes: bool):
    """Only one of the two is there."""
    folder = TARGET / f"apart_below_{closes}".lower()
    shutil.rmtree(folder, ignore_errors=True)
    reads = ABOVE_BASE + (SHUTS if closes else "")
    files = {"common/base": "LIMIT = 10\n", "first/one": reads, "second/two": reads}
    library = INCLUDED.replace("NAME", "common") + INCLUDED.replace("NAME", "second")
    in_cargo(folder, files, library, "second::two")
    apart = load_extension(folder, folder.name)
    assert (apart.number("3"), apart.name("x")) == (13, "x")


@pytest.mark.parametrize("plain", ["", "all"], ids=["tidy", "plain"])
@pytest.mark.parametrize("closes", [False, True])
def test_folders_inside_of_one_that_is_not_there_do_not_meet(
    monkeypatch: pytest.MonkeyPatch, closes: bool, plain: str
):
    """No file of them takes anything from another one."""
    monkeypatch.setenv("CARNELIAN_PLAIN", plain)
    folder = TARGET / f"inner_{closes}_{plain}".lower()
    shutil.rmtree(folder, ignore_errors=True)
    reads = READS + (SHUTS if closes else "")
    files = {"a/x": "X = 1\n", "a/y": "Y = 1\n", "a/x/one": reads, "a/y/two": reads}
    library = INCLUDED.replace("NAME", "y", 1).replace("NAME", "a/y")
    in_cargo(folder, files, library, "y::two")
    inner = load_extension(folder, folder.name)
    assert (inner.number("3"), inner.name("x")) == (3, "x")


GIVES = """from std.json import JsonError, parse_json


def gives(s: str) -> int | str raise JsonError:
    if s == "":
        return "empty"
    return parse_json[int](s) or raise


def takes(one: int | str, error: JsonError | None) -> str:
    if isinstance(one, int):
        return "number"
    return one
"""
# Each of these brings two of the folders together.
JOINS = """from std.json import JsonError
from ..LEFT.it import gives
from ..RIGHT.it import takes

export LEFT_RIGHT to python


def LEFT_RIGHT(s: str) -> str:
    try:
        return takes(gives(s), None)
    except JsonError as e:
        return takes("wrong", e)
"""


@pytest.mark.parametrize("pairs", [["a_b"], ["a_b", "b_c", "a_c"]], ids="-".join)
def test_folders_that_meet_have_the_same_types(pairs: list[str]):
    """Two meet where one file needs both, and a third one meets each of them elsewhere."""
    folder = TARGET / f"joined_{len(pairs)}"
    shutil.rmtree(folder, ignore_errors=True)
    files = {f"{one}/it": GIVES for one in "abc"}
    for pair in pairs:
        left, right = pair.split("_")
        files[f"{pair}/top"] = JOINS.replace("LEFT", left).replace("RIGHT", right)
    library = "".join(INCLUDED.replace("NAME", name.split("/")[0]) for name in files)
    in_cargo(folder, files, library, *[f"{pair}::top" for pair in pairs])

    joined = load_extension(folder, folder.name)
    for pair in pairs:
        call = getattr(joined, pair)
        assert [call(""), call("3"), call("x")] == ["empty", "number", "wrong"]


def shown_in(folders: list[str]) -> list[str]:
    """The modules of these folders that Python gets."""
    return [{"first": "first::one", "second": "second::two"}[one] for one in folders]


def test_a_folder_that_nobody_includes_is_not_asked():
    """Cargo says so in a warning, and builds the rest."""
    folder = TARGET / "causes_lost"
    lost = "export Lost to python\n\n\nclass Lost(Exception):\n    pass\n"
    in_cargo(folder, {"base": BASE, "lost/gone": lost, "near": NEAR}, TOP_TOO, "base", "near")
    causes = load_extension(folder, folder.name)
    assert type(cause(causes.closed)) is causes.Own


NEAR = """from .base import Bad

export Own, closed to python


class Own(Exception):
    pass


def closed() raise Bad:
    try:
        raise Own("own")
    except Own as e:
        raise Bad("closed") from e
"""


def test_an_error_from_elsewhere_has_a_cause_from_here():
    """The file of the outer error stands in another folder, and can ask nobody here."""
    folder = TARGET / "causes_across"
    files = {"near": NEAR.replace(".base", ".deep.base"), "deep/base": BASE}
    in_cargo(folder, files, TOP_TOO + DEEP_TOO, "near", "deep::base")
    causes = load_extension(folder, folder.name)
    with pytest.raises(causes.Bad) as found:
        causes.closed()
    assert type(found.value.__cause__) is causes.Own


USE_ONCE = """import carnelian

carnelian.allow_imports()
import near

try:
    near.closed()
except ValueError as error:
    print(error, type(error.__cause__).__name__, error.__cause__)
"""


def test_a_cause_is_asked_for_its_text_once(tmp_path: Path):
    """The file of the outer error makes the exception, and this one knows the cause."""
    text = "class Own(Exception):\n    def __str__(self) -> str:\n"
    text += '        print("asked")\n        return "said"\n'
    near = NEAR.replace("class Own(Exception):\n    pass\n", text).replace('Own("own")', "Own()")
    write(tmp_path, {"near": near, "base": BASE})
    assert used(tmp_path, USE_ONCE) == ["asked", "closed Own said"]


def test_a_file_that_is_built_alone_names_only_what_it_imports(tmp_path: Path):
    """Another file with an error stands beside them, and changes nothing."""
    write(tmp_path, {"base": BASE, "near": NEAR})
    alone = [to_rust(tmp_path / f"{name}.crn") for name in ("base", "near")]
    write(tmp_path, {"far": NEAR.replace("Own", "Far")})
    assert [to_rust(tmp_path / f"{name}.crn") for name in ("base", "near")] == alone

    base, near = alone
    causes = build_extension("causes_alone", near, base=base)
    assert type(cause(causes.closed)) is causes.Own


def test_a_project_of_cargo_says_which_file_is_wrong(tmp_path: Path):
    """Every file belongs to it, so none is left out."""
    folder = tmp_path / "causes"
    more = {"widgets": WIDGETS, "buttons": BUTTONS, "page": PAGE}
    in_cargo(folder, FILES | more, TOP_TOO + DEEP_TOO, "base")
    command = into_target(["cargo", "build", "--quiet", "--features", "python"])
    built = subprocess.run(
        command, cwd=folder, env=environment(), capture_output=True, encoding="utf-8", check=False
    )
    assert built.returncode != 0
    assert "buttons.crn" in built.stderr and "python::__known" not in built.stderr, built.stderr
