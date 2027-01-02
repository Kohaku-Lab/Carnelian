"""The list and the objects in it can have different lifetimes during a walk."""

import os
from pathlib import Path

import pytest
from test_numeric_defaults import cli
from test_tuple_sources import program

BODIES = """from std.math import hypot as distance, sqrt


class Point:
    x: float
    hits: int


def measure(x: float) -> float:
    return distance(x, 0.0) + sqrt(x * x)


def walk(mutable points: list[Point]):
    for a in points:
        for b in points:
            if a is not b:
                a.hits += int(measure(b.x - a.x))


def main():
    p = Point(1.0, 0)
    q = Point(3.0, 0)
    rows = [p, q, p]
    walk(rows)
    print(p.hits, q.hits, rows[0] is rows[2])
"""


def test_two_shared_walks(tmp_path: Path):
    """The same handle in two positions is still one object; math does not change the list."""
    source = program(tmp_path, BODIES)
    result = cli(source, "run")
    assert result.returncode == 0 and result.stdout == "8 8 True\n", result.stderr
    if os.environ.get("CARNELIAN_PLAIN"):
        return
    built = cli(source, "build")
    assert built.returncode == 0, built.stderr
    walk = built.stdout.split("pub fn walk(")[1].split("\n}")[0]
    assert walk.count(".iter()") == 2 and "points.borrow()" in walk, walk
    assert "clone()" not in walk and "while " not in walk
    assert "!std::ptr::eq(crn::place(a), crn::place(b))" in walk, walk


@pytest.mark.parametrize("mutation", ["append", "replace"])
def test_same_name_is_not_the_math_function(tmp_path: Path, mutation: str):
    """A local function can change the list through a second name, even without resizing it."""
    change = "items.append(3)" if mutation == "append" else "items[1] = 3"
    source = program(
        tmp_path,
        f"""def hypot(mutable items: list[int]):
    {change}


def walk(mutable xs: list[int]):
    alias = xs
    for x in xs:
        print(x)
        if x == 1:
            hypot(alias)


def main():
    xs = [1, 2]
    walk(xs)
""",
    )
    expected = "1\n2\n3\n" if mutation == "append" else "1\n3\n"
    result = cli(source, "run")
    assert result.returncode == 0 and result.stdout == expected, result.stderr


def test_foreign_effect_is_still_unknown(tmp_path: Path):
    """A function in another file is not a trusted primitive, even with the same spelling."""
    (tmp_path / "local.crn").write_text("def hypot(x: float) -> float:\n    return x\n")
    text = """from .local import hypot


def read(xs: list[float]):
    for x in xs:
        print(hypot(x))


def main():
    read([1.0])
"""
    source = program(tmp_path, text)
    built = cli(source, "build")
    assert built.returncode == 0, built.stderr
    read = built.stdout.split("pub fn read(")[1].split("\n}")[0]
    assert "crn::item(" in read and ".iter()" not in read, read
    result = cli(source, "run")
    assert result.returncode == 0 and result.stdout == "1.0\n", result.stderr
