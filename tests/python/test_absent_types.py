"""What may be None as the `T` of something in another file that says None where there is nothing."""

from pathlib import Path

import pytest
from test_run import run

KIT = """def has[T](items: dict[str, T], key: str) -> bool:
    return items.get(key) is not None


def last[T](items: list[T]) -> T:
    return items[-1]


class Shelf[T]:
    items: list[T]

    def first(self) -> T | None:
        return self.items[0] if len(self.items) > 0 else None
"""

THROUGH = """from .kit import has


def through[U](items: dict[str, U]) -> bool:
    return has(items, "b")
"""

MAIN = """

def main():
    ages: dict[str, int | None] = {"a": 1, "b": None}
    items: list[int | None] = [1, None]
"""

CONSTANT = """from .kit import has

AGES: dict[str, int | None] = {"b": None}
IS_THERE = has(AGES, "b")


def main():
    print(IS_THERE)
"""


@pytest.mark.parametrize(
    ("imports", "line", "name", "of"),
    [
        ("from .kit import has", 'print(has(ages, "b"))', "T", "has"),
        ("from .through import through", "print(through(ages))", "U", "through"),
        ("from .kit import Shelf", "print(Shelf(items).first())", "T", "Shelf"),
        ("from .kit import Shelf", "shelf: Shelf[int | None] = Shelf([])", "T", "Shelf"),
    ],
    ids=["a_function", "through_another_file", "a_class", "a_written_type"],
)
def test_it_is_refused_where_it_is_given(
    tmp_path: Path, imports: str, line: str, name: str, of: str
):
    """The file that gives it is told, as the other one is right by itself."""
    (tmp_path / "kit.crn").write_text(KIT, encoding="utf-8")
    (tmp_path / "through.crn").write_text(THROUGH, encoding="utf-8")
    code, out, wrong = run(tmp_path, f"{imports}\n{MAIN}    {line}\n")
    assert (code, out) == (1, "")
    assert wrong.startswith("main.crn:7:")
    assert f"type: `{name}` of `{of}` cannot be int | None" in wrong


def test_a_value_of_the_whole_file_is_looked_at(tmp_path: Path):
    """It is made before any function of its file is checked."""
    (tmp_path / "kit.crn").write_text(KIT, encoding="utf-8")
    code, out, wrong = run(tmp_path, CONSTANT)
    assert (code, out) == (1, "")
    assert wrong.startswith("main.crn:4:12: type: `T` of `has` cannot be int | None")


def test_it_goes_where_nothing_says_none(tmp_path: Path):
    """`last` gives what it has, and `has` takes what is there for sure."""
    (tmp_path / "kit.crn").write_text(KIT, encoding="utf-8")
    lines = '    print(last(items), len(ages), has({"a": 1}, "b"))\n'
    code, out, wrong = run(tmp_path, f"from .kit import has, last\n{MAIN}{lines}")
    assert (code, out, wrong) == (0, "None 2 False\n", "")
