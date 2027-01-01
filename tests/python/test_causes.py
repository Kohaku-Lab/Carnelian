"""What caused an error, as Python has it, where no single file knows all the classes."""

import subprocess
import sys
from pathlib import Path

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
