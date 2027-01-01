"""Exported things with more fields than a tuple of Rust has room for."""

import subprocess
import sys
from pathlib import Path

FIELDS = [f"f{at}" for at in range(14)]
NAMES = ", ".join(FIELDS)
PARAMS = ", ".join(f"{name}: int" for name in FIELDS)
LINES = "\n".join(f"    {name}: int" for name in FIELDS)

MANY = f"""
export Shape, Row, Wrong, made, fails to python

enum Shape:
    Wide({PARAMS})
    Empty

class Row:
{LINES}

class Wrong(Exception):
{LINES}

def made({PARAMS}) -> Shape:
    return Shape.Wide({NAMES})

def fails({PARAMS}) raise Wrong:
    raise Wrong({NAMES})
"""
USED = f"""
import copy
import pickle

import carnelian

carnelian.allow_imports()

from many import *

numbers = list(range(14))
names = {FIELDS!r}
shape = Shape.Wide(*numbers)
assert Shape.Wide.__match_args__ == tuple(names)
match shape:
    case Shape.Wide({NAMES}):
        assert [{NAMES}] == numbers
    case _:
        raise SystemExit("no match")
assert shape == made(*numbers) == Shape.Wide(**dict(zip(names, numbers)))

row = Row(*numbers)
for one in [shape, row]:
    assert [getattr(one, name) for name in names] == numbers
    assert repr(one).count("=") == 14
    assert pickle.loads(pickle.dumps(one)) == copy.deepcopy(one) == one
try:
    fails(*numbers)
except Wrong as error:
    assert [getattr(error, name) for name in names] == numbers
    print("ended")
"""


def test_fourteen_fields(tmp_path: Path):
    """An enum, a class, an error and a function go over with all of them."""
    (tmp_path / "many.crn").write_text(MANY.lstrip(), encoding="utf-8")
    (tmp_path / "main.py").write_text(USED, encoding="utf-8")
    command = [sys.executable, "main.py"]
    ran = subprocess.run(command, cwd=tmp_path, capture_output=True, text=True, encoding="utf-8")
    assert (ran.returncode, ran.stdout) == (0, "ended\n"), ran.stdout + ran.stderr
