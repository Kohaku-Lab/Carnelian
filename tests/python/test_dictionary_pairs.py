"""Dictionary sources retain the shape of their pairs, with Python as reference."""

import subprocess
import sys
from pathlib import Path

import pytest
from test_numeric_defaults import cli
from test_tuple_sources import program


@pytest.mark.parametrize("action", ["dict", "update"])
def test_pairs_in_lists_and_tuples(tmp_path: Path, action: str):
    """Use the same literal, stored and computed inputs on both sides."""
    sources = [
        "[[1, 2], [3, 4], [1, 8]]",
        "[(1, 2), (3, 4)]",
        "([1, 2], [3, 4])",
        "((1, 2), (3, 4))",
        "rows",
        "fixed",
        "[pair for pair in rows]",
        "[[n, n + 1] for n in range(4)]",
        "([n, n + 1] for n in range(4))",
        "[(n, n + 1) for n in range(4)]",
        "((n, n + 1) for n in range(4))",
        "[]",
    ]
    text = """def main():
    rows: list[list[int]] = [[5, 6], [7, 8]]
    fixed = ([9, 10], [11, 12])
"""
    for i, source in enumerate(sources):
        make = f"dict({source})" if action == "dict" else f"{{}}\n    d{i}.update({source})"
        text += f"    d{i}: dict[int, int] = {make}\n    print(d{i})\n"
    text += "    print(rows, fixed)\n"
    expected = subprocess.check_output([sys.executable, "-c", text + "\nmain()"], encoding="utf8")
    result = cli(program(tmp_path, text), "run")
    assert result.returncode == 0, result.stderr
    assert result.stdout == expected


def test_pair_element_hints(tmp_path: Path):
    """The two cells of a tuple can receive different hints, unlike a list."""
    text = """def main():
    counts: dict[str, list[int]] = dict([("a", [])])
    counts.update([("b", [])])
    numbers: dict[i32, i32] = dict([[1, 2]])
    numbers.update([[3, 4]])
    flags: dict[int, float] = dict([(1, 2)] if True else [(2, 3)])
    flags.update(((5, 6),) if True else ((7, 8),))
    print(counts, numbers, flags)
"""
    result = cli(program(tmp_path, text), "run")
    assert result.returncode == 0, result.stderr
    counts = dict([("a", []), ("b", [])])
    numbers = dict([[1, 2], [3, 4]])
    assert result.stdout == f"{counts} {numbers} {dict([(1, 2.0), (5, 6.0)])}\n"


@pytest.mark.parametrize("action", ["dict", "update"])
def test_mixed_pair_is_a_tuple(tmp_path: Path, action: str):
    """Python accepts unlike list items. Carnelian requires one item type, so suggest a tuple."""
    make = 'dict([["a", 1]])' if action == "dict" else '{}\n    d.update([["a", 1]])'
    text = f"def main():\n    d: dict[str, int] = {make}\n    print(d)\n"
    expected = subprocess.check_output([sys.executable, "-c", text + "\nmain()"], encoding="utf8")
    result = cli(program(tmp_path, text), "check")
    assert result.returncode == 1 and "a list has one item type" in result.stderr, result.stderr
    assert 'dict([("a", 1)])' in result.stderr, result.stderr
    if action == "dict":
        untyped = cli(program(tmp_path, text.replace(": dict[str, int]", "")), "check")
        assert untyped.returncode == 1 and 'dict([("a", 1)])' in untyped.stderr, untyped.stderr
    fixed = text.replace('["a", 1]', '("a", 1)')
    result = cli(program(tmp_path, fixed), "run")
    assert result.returncode == 0 and result.stdout == expected, result.stderr


@pytest.mark.parametrize("action", ["dict", "update"])
def test_bad_pair_length_is_checked_when_unpacked(tmp_path: Path, action: str):
    """A variable-length list does not promise two items until unpacking."""
    make = "dict([[1, 2, 3]])" if action == "dict" else "{}\n    d.update([[1, 2, 3]])"
    text = f'def main():\n    print("before")\n    d: dict[int, int] = {make}\n    print(d)\n'
    expected = subprocess.run(
        [sys.executable, "-c", text + "\nmain()"], capture_output=True, encoding="utf8", check=False
    )
    assert expected.returncode == 1 and "ValueError" in expected.stderr
    result = cli(program(tmp_path, text), "run")
    assert result.returncode == 101 and result.stdout == expected.stdout == "before\n", result
    assert "main.crn:" in result.stderr and "this is a bug" not in result.stderr
