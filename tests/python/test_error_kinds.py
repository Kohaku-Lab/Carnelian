"""Errors that are a kind of others, where each file knows a part of them."""

import subprocess
import sys
from pathlib import Path

import pytest
from test_family_files import write
from test_run import run

ERRORS = """class AppError(Exception):
    code: int

    def label(self) -> str:
        return f"app {self.code}"
"""

CONFIG = """from .errors import AppError


class ConfigError(AppError):
    path: str

    def label(self) -> str:
        return f"config {self.path}"


class DeepError(ConfigError):
    line: int


def load(n: int) -> str raise AppError:
    if n == 0:
        raise AppError(1)
    if n == 1:
        raise ConfigError(2, "x")
    raise DeepError(3, "y", 7)
"""

USES = """from .configs import load
from .errors import AppError


def known(n: int) -> str:
    try:
        return load(n)
    except AppError as e:
        return f"{e.code} {e.label()} {e}"


def passed(n: int) -> str raise AppError:
    try:
        return load(n)
    except AppError as e:
        e.code += 10
        raise
"""

MAIN = """from .configs import ConfigError, DeepError
from .errors import AppError
from .uses import known, passed


def main():
    for n in range(3):
        print(known(n))
        try:
            print(passed(n))
        except DeepError as e:
            print("deep", e.code, e.line)
        except ConfigError as e:
            print("config", e.code, e.path)
        except AppError as e:
            print("app", e.code)
"""


def test_a_file_that_knows_only_the_error_above_gives_on_what_came(tmp_path: Path):
    """The error is made in one file, changed in another, and told apart in a third."""
    write(tmp_path, {"errors": ERRORS, "configs": CONFIG, "uses": USES})
    code, out, wrong = run(tmp_path, MAIN)
    assert (code, wrong) == (0, "")
    assert out.splitlines() == [
        "1 app 1 AppError(code=1)",
        "app 11",
        "2 config x ConfigError(code=2, path='x')",
        "config 12 x",
        "3 config y DeepError(code=3, path='y', line=7)",
        "deep 13 7",
    ]


def test_an_error_that_nobody_catches_says_its_own_name(tmp_path: Path):
    """What stops the program is the error that was raised, not the one that the function names."""
    write(tmp_path, {"errors": ERRORS, "configs": CONFIG})
    main = "from .configs import load\n\n\ndef main():\n    print(load(1) or stop)\n"
    code, out, wrong = run(tmp_path, main)
    assert code != 0 and out == ""
    assert "ConfigError(code=2, path='x')" in wrong


QUIET = """class Quiet(Exception):
    pass


class Below(Quiet):
    pass


class Box(Exception):
    pass


class Said(Exception):
    def __str__(self) -> str:
        return ""


def one(n: int) raise Quiet:
    if n == 0:
        raise Quiet("")
    if n == 1:
        raise Below("")
    try:
        one(1)
    except Quiet as e:
        raise Quiet("") from e


def several(n: int) raise Quiet, Box, Said:
    if n == 0:
        raise Box()
    if n == 1:
        raise Said()
    one(1) or raise
"""


@pytest.mark.parametrize(
    ("call", "named"),
    [
        ("one(0)", "Quiet"),
        ("one(1)", "Below"),
        ("one(2)", "Quiet: Below"),
        ("several(0)", "Box"),
        ("several(1)", "Said"),
        ("several(2)", "Below"),
    ],
)
def test_a_stop_names_an_error_without_a_text(tmp_path: Path, call: str, named: str):
    """The line that tells of it is never empty, also with a cause and from another file."""
    write(tmp_path, {"quiet": QUIET})
    main = f"from .quiet import {call[:-3]}\n\n\ndef main():\n    {call} or stop\n"
    code, out, wrong = run(tmp_path, main)
    assert code != 0 and out == ""
    assert wrong.strip().splitlines()[-1].endswith(f"main.crn:5: {named}"), wrong


@pytest.mark.parametrize(
    ("lines", "named"),
    [
        ("raise Quiet()", "Quiet"),
        ("raise Below()", "Below"),
        ("raise Said()", "Said"),
        ("raise Box()", "Box"),
        ("one(2) or raise", "Quiet: Below"),
        ('raise Quiet("loud")', "loud"),
    ],
)
def test_a_main_that_raises_names_an_error_without_a_text(tmp_path: Path, lines: str, named: str):
    """The program ends with that line alone."""
    main = f"{QUIET}\n\ndef main() raise Quiet, Said, Box:\n    {lines}\n"
    assert run(tmp_path, main) == (1, "", f"{named}\n")


def test_an_iterator_names_an_error_without_a_text(tmp_path: Path):
    """Nobody is there to catch what closing it raises."""
    main = (
        "class Quiet(Exception):\n    pass\n\n\nclass Gate:\n    n: int\n\n"
        "    def __enter__(self) -> Gate:\n        return self\n\n"
        "    def __exit__(mutable self, failed: bool, error: Exception | None) raise Quiet:\n"
        '        raise Quiet("")\n\n\n'
        "def items() -> yield int raise Quiet:\n    with Gate(1):\n        yield 1\n\n\n"
        "def main():\n    it = items()\n    print(next(it) or stop)\n"
    )
    code, out, wrong = run(tmp_path, main)
    assert (code, out) == (0, "1\n")
    assert "closing an iterator: Quiet" in wrong


def test_two_files_may_have_an_error_of_the_same_name(tmp_path: Path):
    """Each is known by its file."""
    other = CONFIG.replace("def load", "def other").replace("path: str", "name: str")
    other = other.replace("self.path", "self.name")
    main = """from .configs import ConfigError, load
from .errors import AppError
from .others import other


def one(n: int) -> str raise AppError:
    if n == 0:
        return load(1) or raise
    return other(1) or raise


def main():
    for n in range(2):
        try:
            print(one(n))
        except ConfigError as e:
            print("here", e.path)
        except AppError as e:
            print("there", e)
"""
    write(tmp_path, {"errors": ERRORS, "configs": CONFIG, "others": other})
    expected = "here x\nthere ConfigError(code=2, name='x')\n"
    assert run(tmp_path, main) == (0, expected, "")


def test_a_cause_is_the_error_that_was_raised(tmp_path: Path):
    """A stop writes the errors that led to it, each by its own name."""
    write(tmp_path, {"errors": ERRORS, "configs": CONFIG})
    main = """from .configs import load
from .errors import AppError


class OtherError(Exception):
    pass


def f() -> str raise OtherError:
    try:
        return load(1)
    except AppError as e:
        e.code = 9
        raise OtherError("other") from e


def main():
    print(f() or stop)
"""
    code, _, wrong = run(tmp_path, main)
    assert code != 0
    assert "other" in wrong and "ConfigError(code=9, path='x')" in wrong


YIELDS = """from .configs import ConfigError
from .errors import AppError


def inner() -> yield int raise ConfigError:
    yield 1
    raise ConfigError(2, "items")


def outer(fails: bool) -> yield int raise AppError:
    for one in inner() or raise:
        yield one
    if fails:
        raise AppError(3)


def walk(mutable all: Iterator[int] raise AppError) -> str:
    found = 0
    try:
        for one in all:
            found += one
    except ConfigError as e:
        return f"{found} {e.path}"
    except AppError as e:
        return f"{found} {e.code}"
    return "none"


def main():
    wide = outer(True)
    own: Iterator[int] raise AppError = inner()
    print(walk(wide), walk(own))
"""


def test_an_iterator_gives_the_error_that_was_raised(tmp_path: Path):
    """One with fewer errors fits where the one above is named."""
    write(tmp_path, {"errors": ERRORS, "configs": CONFIG})
    assert run(tmp_path, YIELDS) == (0, "1 items 1 items\n", "")


CLOSES = """from .configs import ConfigError, load
from .errors import AppError


class Gate:
    fails: bool

    def __enter__(self) -> Gate:
        return self

    def __exit__(mutable self, failed: bool, error: Exception | None) raise AppError:
        if self.fails:
            raise ConfigError(5, "closing")


async def work(n: int) -> str raise AppError:
    return load(n) or raise


async def both() -> str raise AppError:
    together:
        a = await work(1) or raise
        b = await work(9) or raise
    return a + b


def closed(fails: bool, n: int) -> str:
    try:
        with Gate(fails):
            return load(n)
    except ConfigError as e:
        return f"config {e.code} {e.path}"
    except AppError as e:
        return f"app {e.code}"


async def main():
    print(closed(True, 0), closed(False, 1), closed(False, 0))
    try:
        print(await both())
    except ConfigError as e:
        print("group", e.code, e.path)
    except AppError as e:
        print("group", e.code)
"""


def test_what_closes_a_scope_or_a_group_keeps_its_error(tmp_path: Path):
    """The error of closing wins, and a group gives on the first one as what it is."""
    write(tmp_path, {"errors": ERRORS, "configs": CONFIG})
    expected = "config 5 closing config 2 x app 1\ngroup 2 x\n"
    assert run(tmp_path, CLOSES) == (0, expected, "")


USE = """import carnelian

carnelian.allow_imports()
from configs import ConfigError, load
from errors import AppError

print(issubclass(ConfigError, AppError), AppError.__bases__ == (Exception,))
for n in range(3):
    try:
        load(n)
    except ConfigError as e:
        print("config", e.code, e.path, e)
    except AppError as e:
        print("app", e.code, e)
    except TypeError as e:
        print(e)
"""


def test_python_gets_the_exception_of_what_was_raised(tmp_path: Path):
    """The function names the error above. One that Python does not have is a `TypeError`."""
    # Python has no methods of an error.
    errors = "export AppError to python\n\n\nclass AppError(Exception):\n    code: int\n"
    configs = CONFIG.replace("AppError\n", "AppError\n\nexport ConfigError, load to python\n", 1)
    label = '\n    def label(self) -> str:\n        return f"config {self.path}"\n'
    assert label in configs
    configs = configs.replace(label, "")
    write(tmp_path, {"errors": errors, "configs": configs})
    (tmp_path / "use.py").write_text(USE, encoding="utf-8")

    ran = subprocess.run(
        [sys.executable, "use.py"], cwd=tmp_path, capture_output=True, encoding="utf-8", check=False
    )
    assert ran.returncode == 0, ran.stderr
    assert ran.stdout.splitlines() == [
        "True True",
        "app 1 AppError(code=1)",
        "config 2 x ConfigError(code=2, path='x')",
        "cannot export DeepError as ConfigError: DeepError(code=3, path='y', line=7)",
    ]


CHAINS = """export AppError, ConfigError, MidError, Other, go, chain to python


class AppError(Exception):
    code: int


class MidError(AppError):
    pass


class ConfigError(MidError):
    path: str


class Other(Exception):
    pass


class Gate:
    fails: bool

    def __enter__(self) -> Gate:
        return self

    def __exit__(mutable self, failed: bool, error: Exception | None) raise AppError:
        if self.fails:
            raise ConfigError(9, "gate")


def load(n: int) -> int raise AppError:
    if n == 1:
        raise ConfigError(1, "p")
    if n == 2:
        raise MidError(2)
    return n


def go(n: int, fails: bool) -> int raise AppError:
    with Gate(fails):
        return load(n) or raise


def chain(n: int) -> int raise MidError, Other:
    try:
        return load(n)
    except MidError as e:
        e.code += 1
        raise ConfigError(5, "chain") from e
    except AppError:
        raise Other("o")
"""

USE_CHAINS = """import carnelian

carnelian.allow_imports()
import chains

all = [(chains.go, (1, True)), (chains.go, (2, False))]
all += [(chains.chain, (1,)), (chains.chain, (2,))]
for call, given in all:
    try:
        call(*given)
    except chains.AppError as e:
        print(repr(type(e).__name__), e.code, "|", repr(e.__cause__), "|", repr(e.__context__))
"""


def test_every_exception_of_a_chain_is_what_was_raised(tmp_path: Path):
    """The cause has what the handler changed. The error under way is the context."""
    write(tmp_path, {"chains": CHAINS})
    (tmp_path / "use.py").write_text(USE_CHAINS, encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "use.py"], cwd=tmp_path, capture_output=True, encoding="utf-8", check=False
    )
    assert ran.returncode == 0, ran.stderr
    assert ran.stdout.splitlines() == [
        "'ConfigError' 9 | None | ConfigError(\"ConfigError(code=1, path='p')\")",
        "'MidError' 2 | None | None",
        "'ConfigError' 5 | ConfigError(\"ConfigError(code=2, path='p')\") | None",
        "'ConfigError' 5 | MidError('MidError(code=3)') | None",
    ]


def test_an_exception_needs_the_one_above_it(tmp_path: Path):
    """Python would not know what it is a kind of."""
    write(tmp_path, {"errors": ERRORS})
    main = (
        "from .errors import AppError\n\nexport BadError to python\n\n\n"
        "class BadError(AppError):\n    pass\n\n\ndef main():\n    pass\n"
    )
    code, _, wrong = run(tmp_path, main)
    assert code == 1
    assert "Python needs `AppError`, too, which `BadError` is a kind of" in wrong


LOGS = """from .errors import AppError


class Log:
    last: AppError | None = None


def load() raise AppError:
    raise AppError(1)


def logged(mutable log: Log) raise AppError:
    try:
        load()
    except AppError as e:
        log.last = e
        raise
"""

LOGGED = """from .errors import AppError
from .logs import Log, logged


def main():
    log = Log()
    try:
        logged(log)
    except AppError as e:
        CHANGES
        if log.last is not None:
            print(log.last.code, e.code)
"""


def test_an_error_that_stays_in_one_file_cannot_change_in_another(tmp_path: Path):
    """What stays in the log would not see it. Without a change both may have it."""
    write(tmp_path, {"errors": ERRORS, "logs": LOGS})
    code, _, wrong = run(tmp_path, LOGGED.replace("CHANGES", "e.code += 1"))
    assert code == 1
    assert "stays in something else when it is raised, and main.crn:10 changes `AppError`" in wrong

    assert run(tmp_path, LOGGED.replace("CHANGES", "pass")) == (0, "1 1\n", "")


CALLS = """from .configs import load
from .errors import AppError


def apply(f: (AppError), e: AppError):
    f(e)


def up(f: (AppError)) raise AppError:
    try:
        load(1)
    except AppError as e:
        apply(f, e)
        raise
"""

CALLED = """from .calls import up
from .errors import AppError


def main():
    xs: list[AppError] = []
    try:
        up(lambda e: xs.append(e))
    except AppError as e:
        CHANGES
        print([x.label() for x in xs], e.label())
"""


def test_a_callback_of_another_file_may_keep_an_error(tmp_path: Path):
    """Nobody in the file with the callback knows who changes it."""
    write(tmp_path, {"errors": ERRORS, "configs": CONFIG, "calls": CALLS})
    code, _, wrong = run(tmp_path, CALLED.replace("CHANGES", "e.code += 1"))
    assert code == 1
    assert "calls.crn:13:9" in wrong and "main.crn:10 changes `AppError`" in wrong

    expected = (0, "['config x'] config x\n", "")
    assert run(tmp_path, CALLED.replace("CHANGES", "pass")) == expected


SHOWS = """from .errors import AppError


class Log:
    all: list[AppError]


def label(e: AppError) -> str:
    return e.label()


def copied(log: Log) -> Log:
    return clone(log)
"""

SHOWN = """from .configs import ConfigError, DeepError
from .errors import AppError
from .shows import Log, copied, label


def load() raise ConfigError:
    raise DeepError(3, "y", 7)


def main():
    log = Log([])
    try:
        load()
    except ConfigError as e:
        log.all.append(e)
        other = copied(log)
        print(label(e), label(other.all[0]), other.all[0], len(log.all))
"""


def test_an_error_goes_to_a_file_that_knows_only_the_one_above(tmp_path: Path):
    """As an argument, in a list, and in a copy, it stays what it is."""
    write(tmp_path, {"errors": ERRORS, "configs": CONFIG, "shows": SHOWS})
    expected = "config y config y DeepError(code=3, path='y', line=7) 1\n"
    assert run(tmp_path, SHOWN) == (0, expected, "")


ERRS = """class In(Exception):
    tags: list[int]


class In2(In):
    k: int


class Said(Exception):
    a: int

    def __str__(self) -> str:
        return "text"


class Plain(Exception):
    pass
"""

OUTS = """from .errs import In, In2, Plain, Said


class Out(Exception):
    inner: In
    said: Said | None
    plain: list[Plain]


def one() raise In:
    raise In2([1], 2)


def two() raise Said:
    raise Said(5)


def three() raise Plain:
    raise Plain("p")


def out() raise Out:
    try:
        one()
    except In as e:
        try:
            two()
        except Said as s:
            try:
                three()
            except Plain as p:
                raise Out(e, s, [p])
"""

SHOWS_ALL = """from .errs import Plain, Said
from .outs import Out, out, three, two


def main():
    try:
        out()
    except Out as e:
        print(e, repr(e), repr(e.inner))
    try:
        two()
    except Said as e:
        print(repr(e), f"{e!r}", e)
    try:
        three()
    except Plain as e:
        print(repr(e), f"{e!r}", e)
"""


def test_repr_of_errors_from_other_files(tmp_path: Path):
    """Each says its own name and what it holds, where its text says something else."""
    write(tmp_path, {"errs": ERRS, "outs": OUTS})
    whole = "Out(inner=In2(tags=[1], k=2), said=Said(a=5), plain=[Plain('p')])"
    expected = (
        f"{whole} {whole} In2(tags=[1], k=2)\nSaid(a=5) Said(a=5) text\nPlain('p') Plain('p') p\n"
    )
    assert run(tmp_path, SHOWS_ALL) == (0, expected, "")
