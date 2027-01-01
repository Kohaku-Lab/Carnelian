"""Errors of a program that Python catches as one of its own."""

import subprocess
import sys
from pathlib import Path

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
