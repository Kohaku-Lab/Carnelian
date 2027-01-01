"""One question about several types and the fields that its answers justify."""

from pathlib import Path

import pytest
from test_crate_checks import check
from test_run import run

ERRORS = """class First(Exception):
    code: int
    extra: str


class Second(Exception):
    code: int


class Third(Exception):
    note: str


def problem(n: int) raise First, Second, Third:
    if n == 1:
        raise First(1, "a")
    if n == 2:
        raise Second(2)
    raise Third("other")
"""


def test_shared_field_and_remainder(tmp_path: Path):
    """In a closed handler, the negative branch knows which error remains."""
    source = ERRORS + """

def main():
    for n in [1, 2, 3]:
        try:
            problem(n)
        except Exception as e:
            if isinstance(e, (First, Second)):
                print(e.code)
            else:
                print(e.note)
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == "1\n2\nother\n"


def test_nested_tests_keep_the_intersection(tmp_path: Path):
    """Each later question can eliminate alternatives of the first one."""
    source = ERRORS + """

def show(error: Exception):
    if isinstance(error, (First, Second)):
        if isinstance(error, (First, Third)):
            print(error.extra)
        else:
            print(error.code)
        if not isinstance(error, Second):
            print(error.extra)


def main():
    show(First(1, "only first"))
    show(Second(2))
    show(Third("skip"))
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == "only first\nonly first\n2\n"


def test_open_error_and_single_evaluation(tmp_path: Path):
    """The tested expression runs once even when only the second type matches."""
    source = ERRORS + """

def fetch() -> Exception:
    print("once")
    return Second(8)


def show(e: Exception):
    if isinstance(e, (First, Second)) and e.code > 0:
        print(e.code)


def main():
    print(isinstance(fetch(), (First, Second)))
    show(First(7, "ok"))
    show(Second(8))
    show(Third("skip"))
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == "once\nTrue\n7\n8\n"


@pytest.mark.parametrize("declaration", ["type Item = Left | Right | Other", ""])
def test_non_error_classes(tmp_path: Path, declaration: str):
    """Union alternatives and subclasses both allow a field of the same type."""
    base = "" if declaration else "class Item:\n    pass\n"
    parent = "" if declaration else "(Item)"
    source = f"""{base}
class Left{parent}:
    name: str


class Right{parent}:
    name: str


class Other{parent}:
    number: int


{declaration}


def show(item: Item):
    if isinstance(item, (Left, Right)):
        print(item.name)
    else:
        print("other")


def main():
    show(Left("left"))
    show(Right("right"))
    show(Other(7))
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == "left\nright\nother\n"


def test_primitive_union(tmp_path: Path):
    """The last primitive can use its own methods after the other two are excluded."""
    source = """type Key = int | float | str


def show(key: Key):
    if not isinstance(key, (int, float)):
        print(key.upper())
    else:
        print("number")


def main():
    show(5)
    show(1.5)
    show("tag")
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == "number\nnumber\nTAG\n"


@pytest.mark.parametrize("field", ["extra", "note", "code"])
def test_not_shared(tmp_path: Path, field: str):
    """A field requires both the same name and the same type on every candidate."""
    source = ERRORS.replace(
        "class Second(Exception):\n    code: int", "class Second(Exception):\n    code: str"
    )
    source = source.replace("Second(2)", 'Second("two")') + f"""

def show(e: Exception):
    if isinstance(e, (First, Second)):
        print(e.{field})
"""
    (tmp_path / "main.crn").write_text(source)
    result = check(tmp_path, "main.crn")
    assert result.returncode == 1 and f"has no `{field}`" in result.stderr, result.stderr
