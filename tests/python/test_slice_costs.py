"""Slices in loops, with each source, bound and result keeping its own lifetime."""

import os
from pathlib import Path

import pytest
from test_numeric_defaults import cli
from test_tuple_sources import program


@pytest.mark.parametrize("width", ["i64", "bigint"])
def test_repeat_slices_and_tail(tmp_path: Path, width: str):
    """The same table serves both ends of a slice and the last piece outside the loop."""
    source = program(
        tmp_path,
        """def pieces(text: str):
    bounds = [-30, -2, 0, 1, 4, 50]
    for i in bounds:
        for j in bounds:
            print(i, j, text[i:j])
    print(text[1:])


def main():
    for text in ["", "ASCII", "😀é中文"]:
        pieces(text)
""",
    )
    bounds = [-30, -2, 0, 1, 4, 50]
    expected = []
    for text in ["", "ASCII", "😀é中文"]:
        expected.extend(f"{i} {j} {text[i:j]}" for i in bounds for j in bounds)
        expected.append(text[1:])
    result = cli(source, "run", "--int", width)
    assert result.returncode == 0, result.stderr
    assert result.stdout.splitlines() == expected
    rust = cli(source, "build", "--int", width)
    why = cli(source, "explain", "--int", width)
    assert rust.returncode == why.returncode == 0
    if not os.environ.get("CARNELIAN_PLAIN"):
        assert rust.stdout.count("crn::TextSlices::new(text)") == 1
        assert "crn::text_slice(" not in rust.stdout
        assert why.stdout.count("one usize per character") == 1


def test_replaced_text_or_lookup_is_not_indexed(tmp_path: Path):
    """An alias may overwrite the text in a list between two reads."""
    source = program(
        tmp_path,
        """def main():
    rows = ["😀a"]
    other = rows
    text = "first"
    for word in ["small", "é", ""]:
        print(text[1:], rows[0][:1])
        text = word
        other[0] = word
        print(text[:1], rows[0][1:])
""",
    )
    result = cli(source, "run")
    assert result.returncode == 0, result.stderr
    assert result.stdout == "irst 😀\ns mall\nmall s\ne ́\ń e\n \n"
    rust = cli(source, "build")
    assert rust.returncode == 0 and "TextSlices" not in rust.stdout


def test_constant_lent_to_a_reader_and_kept_by_a_list(tmp_path: Path):
    """A constant used to trim text need not be copied, but the result must own its entries."""
    source = program(
        tmp_path,
        """MARKS = "?!中"


def clean(words: list[str]) -> list[str]:
    result = []
    for word in words:
        result.append(word.strip(MARKS))
    result.append(MARKS)
    return result


def main():
    print(clean(["!yes?", "中ok!"]))
""",
    )
    result = cli(source, "run")
    assert result.returncode == 0 and result.stdout == "['yes', 'ok', '?!中']\n", result.stderr
    built = cli(source, "build")
    assert built.returncode == 0, built.stderr
    body = built.stdout.split("pub fn clean(")[1].split("\n}")[0]
    reader, saved = body.split("word.trim_matches", 1)
    assert ": &str = MARKS;" in reader and "MARKS.to_owned()" not in reader
    assert saved.count(".to_owned()") == 2  # The trimmed word and the final entry.


@pytest.mark.parametrize("width", ["i64", "bigint"])
def test_reversing_a_slice_uses_one_copy(tmp_path: Path, width: str):
    """The reversed result is independent even when written back to its source."""
    source = program(
        tmp_path,
        """def main():
    xs = [1, 2, 3, 4]
    for end in [2, -1, 30]:
        xs[:end] = xs[:end][::-1]
        print(xs)
""",
    )
    result = cli(source, "run", "--int", width)
    assert (
        result.returncode == 0 and result.stdout == "[2, 1, 3, 4]\n[3, 1, 2, 4]\n[4, 2, 1, 3]\n"
    ), result.stderr
    rust = cli(source, "build", "--int", width)
    assert rust.returncode == 0, rust.stderr
    if not os.environ.get("CARNELIAN_PLAIN"):
        assert "crn::slice_step(crn::slice(&xs," in rust.stdout


def test_second_slice_keeps_effect_order_and_stop_location(tmp_path: Path):
    """The first read finishes before the next bound can change the original list."""
    source = program(
        tmp_path,
        """def change(mutable xs: list[int]) -> int:
    xs[1] = 9
    print("change")
    return 0


def main():
    xs = [1, 2, 3]
    print(xs[1:][change(xs):], xs)
    for step in [-1, 0]:
        print(xs[:2][::step])
""",
    )
    result = cli(source, "run")
    assert (
        result.returncode != 0 and result.stdout == "change\n[2, 3] [1, 9, 3]\n[9, 1]\n"
    ), result.stderr
    assert "main.crn:11: slice step cannot be zero" in result.stderr
