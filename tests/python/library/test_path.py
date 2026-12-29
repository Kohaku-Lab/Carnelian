"""Compare native path operations with the host and open a file by its joined name."""

from pathlib import Path

from programs import lines

PROGRAM = """
from std.fs import is_file
from std.path import is_absolute, join, name, parent, relative_to


def main():
    path = join(BASE, "reports", "café.txt")
    print(path, parent(path), name(path), is_absolute(path), is_file(path))
    print(relative_to(path, BASE))
    with (open(path) or stop) as file:
        print(file.read() or stop)
"""


def test_native_paths(folder: Path):
    """Use the same path for lexical queries, std.fs and open."""
    path = folder / "reports" / "café.txt"
    path.parent.mkdir()
    path.write_text("tea", encoding="utf-8")
    assert lines(folder, PROGRAM, base=str(folder)) == [
        f"{path} {path.parent} {path.name} True True",
        str(path.relative_to(folder)),
        "tea",
    ]
