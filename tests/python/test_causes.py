"""What caused an error, as Python has it, where no single file knows all the classes."""

import subprocess
import sys
from pathlib import Path

import pytest
from crates import EXTENSION, MANIFEST, ROOT, TARGET, environment, load_extension, renew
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
    return one.name or raise Bad("no name")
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
    [{"widgets": WIDGETS, "buttons": BUTTONS, "page": PAGE}, {"draft": DRAFT}],
    ids=["asked", "named"],
)
def test_a_file_that_is_left_out_is_not_asked(tmp_path: Path, more: dict[str, str]):
    """A file beside the others has an error, too, and cannot become Rust. Nobody needs it."""
    (tmp_path / "deep").mkdir()
    files = {"base": BASE, "deep/other": OTHER, "middle": MIDDLE, "top": TOP}
    write(tmp_path, files | more)
    assert used(tmp_path, USE_ONE) == ["Below b"]


LIBRARY = """include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));

pub mod deep {
    include!(concat!(env!("OUT_DIR"), "/deep/carnelian.rs"));
}

#[cfg(feature = "python")]
#[pyo3::pymodule]
fn causes(module: &pyo3::Bound<'_, pyo3::types::PyModule>) -> pyo3::PyResult<()> {
    base::python::add_to(module)?;
    deep::other::python::add_to(module)?;
    top::python::add_to(module)
}
"""


def in_cargo(folder: Path, files: dict[str, str]):
    """Writes a project of cargo whose `build.rs` turns these files into Rust."""
    for name, text in files.items():
        renew(folder / "src" / f"{name}.crn", text)
    manifest = MANIFEST.replace("NAME", "causes") + EXTENSION.format(name="causes")
    compiler = f"\n[build-dependencies]\ncarnelian = {{ path = {ROOT.as_posix()!r} }}\n"
    renew(folder / "Cargo.toml", manifest + compiler)
    renew(folder / "build.rs", 'fn main() {\n    carnelian::build("src");\n}\n')
    renew(folder / "src/lib.rs", LIBRARY)


def test_a_project_of_cargo_keeps_the_class_of_a_cause():
    """Also where a file with a part in it gives nothing to Python, and without a warning."""
    folder = TARGET / "causes"
    in_cargo(folder, {"base": BASE, "deep/other": OTHER, "middle": MIDDLE, "top": TOP})
    causes = load_extension(folder, "causes")

    with pytest.raises(ValueError) as found:
        causes.three(1)
    assert type(found.value.__cause__) is causes.Below and found.value.__cause__.k == "b"
    with pytest.raises(causes.Bad) as found:
        causes.one("x")
    assert type(found.value.__cause__) is ValueError


def test_a_project_of_cargo_says_which_file_is_wrong(tmp_path: Path):
    """Every file belongs to it, so none is left out."""
    more = {"widgets": WIDGETS, "buttons": BUTTONS, "page": PAGE}
    in_cargo(tmp_path, {"base": BASE, "deep/other": OTHER, "middle": MIDDLE, "top": TOP, **more})
    command = ["cargo", "build", "--quiet", "--features", "python"]
    built = subprocess.run(
        command, cwd=tmp_path, env=environment(), capture_output=True, encoding="utf-8", check=False
    )
    assert built.returncode != 0
    assert "buttons.crn" in built.stderr and "python::known" not in built.stderr, built.stderr
