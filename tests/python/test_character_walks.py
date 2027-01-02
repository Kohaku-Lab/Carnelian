"""A text walk yields one Unicode scalar at a time and keeps the original source."""

import os
from pathlib import Path

import pytest
from test_numeric_defaults import cli
from test_tuple_sources import program


@pytest.mark.parametrize("width", ["i64", "bigint"])
def test_numbered_characters_and_nested_comparisons(tmp_path: Path, width: str):
    """Only scalar operations are required, even when two walks share a comparison."""
    src = program(
        tmp_path,
        """def matches(text: str, other: str) -> int:
    total = 0
    for i, c in enumerate(text, 1):
        if c.isalnum() or c == "_":
            for x in other:
                if x == c:
                    total += i
    return total


def main():
    print(matches("_é中é😀", "中_éé😀"))
    print(matches("", "a"))
""",
    )
    result = cli(src, "run", "--int", width)
    assert result.returncode == 0 and result.stdout == "8\n0\n", result.stderr
    built = cli(src, "build", "--int", width)
    assert built.returncode == 0, built.stderr
    body = built.stdout.split("pub fn matches(")[1].split("\n}")[0]
    assert "collect::<Vec" not in body and "to_owned()" not in body
    if not os.environ.get("CARNELIAN_PLAIN"):
        assert "text.chars()" in body and "other.chars()" in body
        assert ".is_alphanumeric()" in body and "== '_'" in body


def test_a_walk_keeps_the_source_without_lending_the_container(tmp_path: Path):
    """A lookup in a mutable container must not stay open through the loop."""
    src = program(
        tmp_path,
        """class Box:
    word: str


def main():
    box = Box("中é")
    rows = ["a😀b"]
    s = "123"
    out = []
    for x, y, z in zip(rows[0], reversed(box.word), s):
        rows[0] = "left"
        box.word = "right"
        s = "!"
        out.append(x + y + z)
    print(out, rows[0], box.word, s)
""",
    )
    result = cli(src, "run")
    assert result.returncode == 0, result.stderr
    assert result.stdout == "['á1', '😀e2', 'b中3'] left right !\n"


def test_text_walk_owns_only_the_characters_it_keeps(tmp_path: Path):
    """The temporary is evaluated once; kept values outlive it and have string semantics."""
    src = program(
        tmp_path,
        """def fetch() -> str:
    print("fetch")
    return "a😀é"


def main():
    out = [c for c in reversed(fetch()) if c != "e"]
    print(out, list(enumerate(fetch())))
""",
    )
    result = cli(src, "run")
    assert result.returncode == 0, result.stderr
    assert (
        result.stdout
        == "fetch\nfetch\n['́', '😀', 'a'] [(0, 'a'), (1, '😀'), (2, 'e'), (3, '́')]\n"
    )
    built = cli(src, "build")
    assert built.returncode == 0 and "map(|c| c.to_string())" not in built.stdout


def test_strict_zip_stops_where_the_shorter_text_ends(tmp_path: Path):
    """Neither source is evaluated twice or eagerly checked for equal length."""
    src = program(
        tmp_path,
        """def source(text: str) -> str:
    print(text)
    return text


def main():
    for a, b in zip(source("a😀"), source("x"), strict=True):
        print(a, b)
""",
    )
    result = cli(src, "run")
    assert result.returncode != 0 and result.stdout == "a😀\nx\na x\n", result.stderr
    assert "main.crn:7: zip argument 2 is shorter than argument 1" in result.stderr
