"""What Python catches from a function that may raise any error."""

from pathlib import Path

import pytest
from test_causes import used
from test_family_files import write
from test_run import run

LOW = """from std.json import JsonError, parse_json

export Bad, Worse, Tea to python


class Bad(Exception):
    n: int


class Worse(Bad):
    why: str


class Tea(ValueError):
    pass


class Hidden(ValueError):
    k: int


def pick(n: int) raise:
    if n == 0:
        raise Bad(1)
    if n == 1:
        raise Worse(2, "w")
    if n == 2:
        raise Tea("tea")
    if n == 3:
        raise Hidden(3)
    if n == 4:
        raise ValueError("plain value")
    if n == 5:
        raise Exception("plain")
    if n == 6:
        _ = parse_json[int]("{") or raise
    if n == 7:
        _ = int("x") or raise
    if n == 8:
        _ = read_text("not/there") or raise
    if n == 9:
        raise Bad(9) from ValueError("why")
"""

# This file knows none of the errors.
TOP = """from .low import pick

export again, clear, either, run to python


def run(n: int) raise:
    pick(n) or raise


def again(n: int) raise:
    try:
        pick(n)
    except Exception as e:
        raise RuntimeError("again") from e


def clear(n: int) raise:
    try:
        pick(n)
    except Exception as e:
        raise e from None


def either(n: int) raise TypeError, IndexError:
    if n == 0:
        raise TypeError("t")
    raise IndexError("i")
"""

USE = """import carnelian

carnelian.allow_imports()
import low
import top


def told(call, n):
    try:
        call(n)
    except Exception as error:
        cause = error.__cause__
        return error, type(error), None if cause is None else type(cause)


kinds = [low.Bad, low.Worse, low.Tea, ValueError, ValueError]
kinds += [Exception, ValueError, ValueError, FileNotFoundError]
for n, kind in enumerate(kinds):
    error, found, cause = told(top.run, n)
    assert (found, cause) == (kind, None), (n, found, cause)
    error, found, cause = told(top.again, n)
    assert (str(error), found, cause) == ("again", RuntimeError, kind), (n, found, cause)

assert told(top.run, 1)[0].why == "w"
assert str(told(top.run, 3)[0]) == "Hidden(k=3)"
assert told(top.run, 9)[1:] == (low.Bad, ValueError)
assert told(top.clear, 9)[1:] == (low.Bad, None)
assert [told(top.either, n)[1] for n in (0, 1)] == [TypeError, IndexError]
print("all")
"""


def test_an_open_error_is_the_exception_of_what_it_holds(tmp_path: Path):
    """An error that Python does not know is that of its family, with the same text."""
    write(tmp_path, {"low": LOW, "top": TOP})
    assert used(tmp_path, USE) == ["all"]


GATES = """from .low import Bad, pick

export Shut, closes, shuts to python


class Shut(Exception):
    pass


class Opens:
    def __enter__(self) -> Opens:
        return self

    def __exit__(mutable self, failed: bool, error: Exception | None) raise:
        pick(4) or raise


class Gate:
    def __enter__(self) -> Gate:
        return self

    def __exit__(mutable self, failed: bool, error: Exception | None) raise Shut:
        raise Shut("shut")


def closes(n: int) raise:
    with Opens():
        pick(n) or raise


def shuts(n: int) raise:
    with Gate():
        with Opens():
            pick(n) or raise
"""

USE_GATES = """import carnelian

carnelian.allow_imports()
import gates
import low

for call in (gates.closes, gates.shuts):
    for n in (1, 7):
        try:
            call(n)
        except Exception as error:
            one, seen = error, []
            while one is not None:
                seen.append(type(one).__name__)
                one = one.__context__
            print(*seen)
"""


def test_an_open_error_keeps_those_before_it(tmp_path: Path):
    """It may be the one that closes, the one under way, or both."""
    write(tmp_path, {"low": LOW, "gates": GATES})
    assert used(tmp_path, USE_GATES) == [
        "ValueError Worse",
        "ValueError ValueError",
        "Shut ValueError Worse",
        "Shut ValueError ValueError",
    ]


# An error stands in the place of the one above it, and was preceded by another one.
SPEAKS = """export FIRST, Base, Below, Last, run to python


class FIRST(Exception):
    def __str__(self) -> str:
        print("text of FIRST")
        return "first"


class Base(Exception):
    pass


class Below(Base):
    def __str__(self) -> str:
        print("text of Below")
        return "below"


class Last(Exception):
    pass


def below() raise Base:
    raise Below()


class Inner:
    def __enter__(self) -> Inner:
        return self

    def __exit__(mutable self, failed: bool, error: Exception | None) raise Base:
        below() or raise


class Outer:
    def __enter__(self) -> Outer:
        return self

    def __exit__(mutable self, failed: bool, error: Exception | None) raise Last:
        raise Last("last")


def run() raise Last, Base, FIRST:
    with Outer():
        with Inner():
            raise FIRST()
"""

USE_SPEAKS = """import carnelian

carnelian.allow_imports()
import speaks

try:
    speaks.run()
except speaks.Last as error:
    print(type(error.__context__).__name__, type(error.__context__.__context__).__name__)
"""


def test_an_error_before_one_of_a_kind_says_its_text_once(tmp_path: Path):
    """The middle one is a `Below` where the program says `Base`."""
    write(tmp_path, {"speaks": SPEAKS})
    assert used(tmp_path, USE_SPEAKS) == ["text of Below", "text of FIRST", "Below FIRST"]


def test_a_program_that_exports_runs_without_a_warning(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
):
    """The part for Python is left out there, and with it the crate that it needs."""
    monkeypatch.setenv("RUSTFLAGS", "-Dwarnings")
    for name in ("TEMP", "TMP", "TMPDIR"):
        monkeypatch.setenv(name, str(tmp_path))

    source = "export half to python\n\n\ndef half(n: int) -> int:\n    return n // 2\n"
    source += "\n\ndef main():\n    print(half(6))\n"
    assert run(tmp_path, source)[:2] == (0, "3\n")

    (manifest,) = tmp_path.glob("**/program_*/Cargo.toml")
    needs = manifest.read_text(encoding="utf-8").split("[dependencies]")[1]
    assert "carnelian-std" in needs and "python" not in needs
