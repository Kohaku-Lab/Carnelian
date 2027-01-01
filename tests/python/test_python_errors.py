"""Errors of a program that Python catches as one of its own."""

import subprocess
import sys
from pathlib import Path

import pytest
from crates import build_extension, to_rust
from test_family_files import write

BASE = """export BadCount, Coded, Far, Late to python


class BadCount(ValueError):
    pass


class Coded(TypeError):
    code: int
    path: str


class Late(RuntimeError):
    pass


class Far(IndexError):
    pass
"""

COUNTS = """from .base import BadCount, Coded, Far, Late

export BadLine, count, parsed to python


class BadLine(BadCount):
    line: int


def count(n: int) raise BadCount, Coded, Late, Far:
    if n == 0:
        raise BadCount("zero")
    if n == 1:
        raise BadLine("one", 7)
    if n == 2:
        raise Coded(3, "a")
    if n == 3:
        raise Late("late")
    raise Far("far")


def parsed(s: str) -> int raise BadCount:
    try:
        return int(s)
    except ParseError as e:
        raise BadCount("no count") from e
"""

USE = """import pickle

import carnelian

carnelian.allow_imports()
import base
import counts

for n, kind in enumerate([ValueError, ValueError, TypeError, RuntimeError, IndexError]):
    try:
        counts.count(n)
    except kind as e:
        back = pickle.loads(pickle.dumps(e))
        assert type(back) is type(e) and str(back) == str(e) and vars(back) == vars(e)
        print(type(e).__name__, type(e).__base__.__name__, e)

try:
    counts.count(1)
except base.BadCount as e:
    print(e.line, e.message, isinstance(e, ValueError))
try:
    counts.parsed("x")
except ValueError as e:
    print(type(e).__name__, e, e.__cause__)
"""


def test_python_catches_them_as_its_own(tmp_path: Path):
    """`except ValueError` gets `BadCount` and what is below it, also from another file."""
    write(tmp_path, {"base": BASE, "counts": COUNTS})
    (tmp_path / "use.py").write_text(USE, encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "use.py"], cwd=tmp_path, capture_output=True, encoding="utf-8", check=False
    )
    assert ran.returncode == 0, ran.stderr
    assert ran.stdout.splitlines() == [
        "BadCount ValueError zero",
        "BadLine BadCount BadLine(message='one', line=7)",
        "Coded TypeError Coded(code=3, path='a')",
        "Late RuntimeError late",
        "Far IndexError far",
        "7 one True",
        'BadCount no count "x" is no int',
    ]


def test_existing_error_as_its_own_cause(tmp_path: Path):
    """A re-raised subclass gets one additional link, or none when its cause is cleared."""
    source = """from .base import BadCount

export BadLine, relay to python


class BadLine(BadCount):
    line: int


def first() raise BadCount:
    raise BadLine("bad", 2) from BadCount("first")


def relay(clear: bool) raise BadCount:
    try:
        first()
    except BadCount as error:
        if clear:
            raise error from None
        raise error from error
"""
    script = """import carnelian

carnelian.allow_imports()
import relay

for clear in (False, True):
    try:
        relay.relay(clear)
    except relay.BadLine as e:
        chain = []
        at = e
        while at is not None:
            assert len(chain) < 4
            chain.append((type(at).__name__, getattr(at, "message", str(at))))
            at = at.__cause__
        print(chain)
"""
    write(tmp_path, {"base": BASE, "relay": source})
    ran = subprocess.run(
        [sys.executable, "-c", script], cwd=tmp_path, capture_output=True, encoding="utf-8"
    )
    assert ran.returncode == 0, ran.stderr
    assert ran.stdout.splitlines() == [
        "[('BadLine', 'bad'), ('BadLine', 'bad'), ('BadCount', 'first')]",
        "[('BadLine', 'bad')]",
    ]


def test_the_stubs_say_so(tmp_path: Path):
    """A type checker knows what an `except ValueError` gets."""
    write(tmp_path, {"base": BASE})
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "stubs", "base.crn"],
        cwd=tmp_path,
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    assert ran.returncode == 0, ran.stderr
    said = ran.stdout + "".join(one.read_text("utf-8") for one in tmp_path.rglob("*.pyi"))
    for line in (
        "BadCount(ValueError)",
        "Coded(TypeError)",
        "Late(RuntimeError)",
        "Far(IndexError)",
    ):
        assert f"class {line}:" in said


SAYS = """export Missing, Below, Own, Maybe, Quiet, Stops, fails to python


class Missing(ValueError):
    name: str
    path: str

    def __str__(self) -> str:
        return f"no {self.name!r} in {self.path}"


class Below(Missing):
    line: int


class Own(Missing):
    line: int

    def __str__(self) -> str:
        return f"{self.line}: {self.name}"


class Maybe(Exception):
    hint: str | None

    def __str__(self) -> str:
        return self.hint if self.hint is not None else "no hint"


class Quiet(Exception):
    def __str__(self) -> str:
        return ""


class Stops(Exception):
    items: list[int]

    def __str__(self) -> str:
        return str(self.items[3])


def first() raise Missing:
    raise Missing("tea", "shelf")


def fails(n: int) raise Missing, Maybe, Quiet, Stops:
    if n == 0:
        raise Missing("tea", "shelf")
    if n == 1:
        raise Below("salt", "box", 3)
    if n == 2:
        raise Own("rice", "bag", 4)
    if n == 3:
        raise Maybe(None)
    if n == 4:
        raise Maybe("look")
    if n == 5:
        raise Quiet()
    try:
        first()
    except Missing as e:
        raise Stops([1]) from e
"""

USE_SAYS = """import pickle
import traceback

import carnelian

carnelian.allow_imports()
import says

for n in range(6):
    try:
        says.fails(n)
    except Exception as e:
        back = pickle.loads(pickle.dumps(e))
        assert (type(back), str(back), vars(back)) == (type(e), str(e), vars(e))
        print(repr(e), "|", traceback.format_exception_only(e)[-1].strip())
try:
    says.fails(6)
except RuntimeError as e:
    print(str(e).split("says.crn:")[1])
"""


def test_an_error_says_its_text_in_python(tmp_path: Path):
    """Its own `__str__` gives the text, or the one above. One that stops is a `RuntimeError`."""
    write(tmp_path, {"says": SAYS})
    (tmp_path / "use.py").write_text(USE_SAYS, encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "use.py"], cwd=tmp_path, capture_output=True, encoding="utf-8", check=False
    )
    assert ran.returncode == 0, ran.stderr
    assert "panicked" not in ran.stderr
    assert ran.stdout.splitlines() == [
        """Missing("no 'tea' in shelf") | says.Missing: no 'tea' in shelf""",
        """Below("no 'salt' in box") | says.Below: no 'salt' in box""",
        "Own('4: rice') | says.Own: 4: rice",
        "Maybe('no hint') | says.Maybe: no hint",
        "Maybe('look') | says.Maybe: look",
        "Quiet('') | says.Quiet",
        "39: there is no item 3 in a list of 1",
    ]


SHOP = """export Gone, find to python


class Gone(ValueError):
    names: list[str]

    def __str__(self) -> str:
        return f"no {self.names[0]}"


def find(name: str) raise Gone:
    raise Gone([name] if name != "" else [])
"""

COUNTER = """from .shop import Gone, find

export Closed, ask to python


class Closed(Exception):
    pass


def ask(name: str) raise Gone, Closed:
    if name == "closed":
        raise Closed("closed")
    find(name) or raise
"""


def test_an_error_of_another_file_says_its_text(tmp_path: Path):
    """Also where each file is built by itself, and a project of Rust puts them together."""
    write(tmp_path, {"shop": SHOP, "counter": COUNTER})
    shop, counter = to_rust(tmp_path / "shop.crn"), to_rust(tmp_path / "counter.crn")
    texts = build_extension("texts", counter, shop=shop)

    for call in (texts.find, texts.ask):
        with pytest.raises(texts.Gone, match="^no tea$") as found:
            call("tea")
        assert isinstance(found.value, ValueError) and found.value.names == ["tea"]
        with pytest.raises(RuntimeError, match="there is no item 0"):
            call("")


CAUSED = """export Outer, fails, exception to python


class Hidden(Exception):
    items: list[int]

    def __str__(self) -> str:
        return str(self.items[3])

    def __repr__(self) -> str:
        return "Hidden"


class Outer(Exception):
    pass


def fails() raise Outer:
    try:
        raise Hidden([1])
    except Hidden as e:
        raise Outer("outer") from e


def exception(n: int) -> int:
    return n + 1
"""

CLOSED = """export Body, Outer, fails, exception to python


class Body(Exception):
    items: list[int]

    def __str__(self) -> str:
        return str(self.items[3])


class Outer(Exception):
    pass


class Door:
    n: int

    def __enter__(self) -> Door:
        return self

    def __exit__(mutable self) raise Outer:
        raise Outer("outer")


def fails() raise Body, Outer:
    with Door(1):
        raise Body([1])


def exception(n: int) -> int:
    return n + 1
"""

USE_STOPS = """import carnelian

carnelian.allow_imports()
import stops

try:
    stops.fails()
except stops.Outer as e:
    print(e, type(e.__context__).__name__, "no item 3" in str(e.__context__), stops.exception(1))
"""


def printed(folder: Path, program: str) -> str:
    """What a program of Python prints, which ends well."""
    (folder / "use.py").write_text(program, encoding="utf-8")
    command = [sys.executable, "use.py"]
    ran = subprocess.run(command, cwd=folder, capture_output=True, encoding="utf-8", check=False)
    assert ran.returncode == 0, ran.stderr
    assert "panicked" not in ran.stderr
    return ran.stdout


@pytest.mark.parametrize("is_apart", [False, True], ids=["one_file", "two_files"])
@pytest.mark.parametrize("program", [CAUSED, CLOSED], ids=["cause", "context"])
def test_a_text_that_stops_changes_no_other_error(tmp_path: Path, program: str, is_apart: bool):
    """The error around it keeps its class. A function may be called as what makes exceptions is."""
    files = {"stops": program}
    if is_apart:
        name = "Hidden" if program is CAUSED else "Body"
        start = program.index(f"class {name}(")
        end = program.index("\n\n\nclass ", start)
        inner = f"export {name} to python\n\n\n{program[start:end]}\n".replace(
            '\n\n    def __repr__(self) -> str:\n        return "Hidden"', ""
        )
        outer = program[:start] + program[end:].lstrip("\n")
        outer = outer.replace("export Body, ", "export ")
        files = {"stops": f"from .inner import {name}\n\n{outer}", "inner": inner}
    write(tmp_path, files)

    way = "__cause__" if program is CAUSED else "__context__"
    use = USE_STOPS.replace("__context__", way)
    assert printed(tmp_path, use) == "outer RuntimeError True 2\n"


ASKED = """export Said, Around, fails, wraps to python


class Said(Exception):
    n: int

    def __str__(self) -> str:
        print(f"asked {self.n}")
        return f"said {self.n}"


class Around(Exception):
    pass


def fails(n: int) raise Said:
    raise Said(n)


def wraps(n: int) raise Around:
    try:
        fails(n)
    except Said as e:
        raise Around("around") from e
"""

USE_ASKED = """import carnelian

carnelian.allow_imports()
import asked

for call in (asked.fails, asked.wraps):
    try:
        call(3)
    except Exception as e:
        print(repr(e), repr(e.__cause__), str(e), flush=True)
"""


def test_an_error_is_asked_for_its_text_once(tmp_path: Path):
    """What `__str__` does is done once for each error that goes to Python."""
    write(tmp_path, {"asked": ASKED})
    assert printed(tmp_path, USE_ASKED).splitlines() == [
        "asked 3",
        "Said('said 3') None said 3",
        "asked 3",
        "Around('around') Said('said 3') around",
    ]


FIELD = """export Box, BadBox, fails to python


class Box:
    items: list[int]

    def __repr__(self) -> str:
        return str(self.items[3])


class BadBox(Exception):
    box: Box


def fails() raise BadBox:
    raise BadBox(Box([1]))
"""

USE_FIELD = """import carnelian

carnelian.allow_imports()
import field

try:
    field.fails()
except Exception as e:
    print(type(e).__name__, "no item 3" in str(e))
"""


def test_a_field_that_stops_when_it_is_shown_is_a_runtime_error(tmp_path: Path):
    """An error without a `__str__` shows its fields, and one of them has lines of the program."""
    write(tmp_path, {"field": FIELD})
    assert printed(tmp_path, USE_FIELD) == "RuntimeError True\n"


MADE = """export Coded, Count, Loud, Plain, Secret, fail to python


class Coded(Exception):
    code: int
    text: str = "none"

    def __str__(self) -> str:
        return f"{self.code}: {self.text}"


class Plain(Exception):
    pass


class Count(ValueError):
    self_: int


class Secret(Exception):
    _key: str
    at: int


class Loud(Exception):
    xs: list[int]

    def __str__(self) -> str:
        return f"first {self.xs[0]}"


def fail(code: int, text: str) raise Coded:
    raise Coded(code, text)
"""

USE_MADE = """import copy
import pickle

import carnelian

carnelian.allow_imports()
import made
from made import Coded


def told(make):
    try:
        e = make()
    except Exception as why:
        return f"{type(why).__name__}: {str(why).rpartition('crn:')[2]}"
    return f"{e!r} {e.args} {e.__dict__}"


try:
    made.fail(3, "a")
except Coded as error:
    thrown = error


class Below(Coded):
    def __init__(self, extra):
        super().__init__(9, "below")
        self.extra = extra


same = [
    lambda: thrown,
    lambda: Coded(3, "a"),
    lambda: Coded(code=3, text="a"),
    lambda: copy.copy(Coded(3, "a")),
    lambda: copy.deepcopy(thrown),
    lambda: pickle.loads(pickle.dumps(thrown)),
    lambda: pickle.loads(pickle.dumps(Coded(3, "a"))),
]
print({told(make) for make in same})
for make in [
    lambda: Coded(3),
    lambda: Coded(),
    lambda: Coded("x"),
    lambda: Coded(1, "a", 2),
    lambda: Coded(1, other=2),
    lambda: made.Plain("m"),
    lambda: made.Plain(),
    lambda: made.Count(self_=4),
    lambda: made.Secret("k", 2),
    lambda: made.Loud([7]),
    lambda: made.Loud([]),
    lambda: Below("x"),
    lambda: pickle.loads(pickle.dumps(Below("x"))),
]:
    print(told(make))
try:
    raise Coded(5) from thrown
except Coded as error:
    print(error, error.__cause__ is thrown)
"""


def test_python_makes_an_exception_from_its_fields(tmp_path: Path):
    """It is the same as one that the program raised. Wrong arguments are a `TypeError`."""
    write(tmp_path, {"made": MADE})
    below = "Below('9: below') ('9: below',) {'code': 9, 'text': 'below', 'extra': 'x'}"
    assert printed(tmp_path, USE_MADE).splitlines() == [
        """{"Coded('3: a') ('3: a',) {'code': 3, 'text': 'a'}"}""",
        "Coded('3: none') ('3: none',) {'code': 3, 'text': 'none'}",
        "TypeError: Coded() missing 1 required positional argument: 'code'",
        "TypeError: 'str' object cannot be interpreted as an integer",
        "TypeError: Coded() takes from 2 to 3 positional arguments but 4 were given",
        "TypeError: Coded() got an unexpected keyword argument 'other'",
        "Plain('m') ('m',) {'message': 'm'}",
        "Plain('') ('',) {'message': ''}",
        "Count('Count(self_=4)') ('Count(self_=4)',) {'self_': 4}",
        """Secret("Secret(_key='k', at=2)") ("Secret(_key='k', at=2)",) {'at': 2}""",
        "Loud('first 7') ('first 7',) {'xs': [7]}",
        "RuntimeError: 29: there is no item 0 in a list of 0",
        below,
        below,
        "5: none True",
    ]


def test_a_file_of_errors_alone_compiles_without_a_warning(tmp_path: Path):
    """Nothing in it raises one. Another file beside it has a text of its own."""
    alone = "export Missing to python\n\n\nclass Missing(ValueError):\n    name: str\n"
    text = '\n    def __str__(self) -> str:\n        return f"no {self.name}"\n'
    write(tmp_path, {"plain": alone, "says": (alone + text).replace("Missing", "Says")})
    plain, says = to_rust(tmp_path / "plain.crn"), to_rust(tmp_path / "says.crn")
    errors = build_extension("errors_alone", plain, says=says)
    assert issubclass(errors.Missing, ValueError) and issubclass(errors.Says, ValueError)
