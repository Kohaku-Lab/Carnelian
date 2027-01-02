"""Only what a program copies has to be something that can be copied."""

import subprocess
import sys
from pathlib import Path

import pytest
from test_causes import used
from test_family_files import write

WORDS = """from std.regex import find_iter
from std.sqlite import Database, connect


class Found:
    text: str
    low: bool = False


class Store:
    database: Database


def words(text: str) -> list[Found]:
    return [Found(one.text) for one in find_iter("[a-z]+", text)]
"""
CLONED = WORDS + """

def main():
    found = words("ab cd")
    other = clone(found)
    other[0].text = "x"
    store = Store(connect(":memory:") or stop)
    for row in store.database.rows[int](t"select 7") or stop:
        print(found[0].text, other[0].text, row)
"""
EXPORTED = (
    WORDS.replace("\n\n\nclass Found", "\n\nexport Found, words to python\n\n\nclass Found", 1)
    + """

def stored() -> int:
    store = Store(connect(":memory:") or stop)
    return len(store.database.rows[int](t"select 7") or stop)
"""
)
USE = """import carnelian

carnelian.allow_imports()
import copy
import words

found = words.words("ab cd")
other = copy.deepcopy(found[0])
other.text = "x"
print(found[0].text, other.text, len(found))
"""


@pytest.fixture(params=["", "all"], ids=["tidy", "plain"])
def each_way(request: pytest.FixtureRequest, monkeypatch: pytest.MonkeyPatch):
    """Both ways to print a program, without a warning."""
    monkeypatch.setenv("CARNELIAN_PLAIN", request.param)
    monkeypatch.setenv("RUSTFLAGS", "-Dwarnings")


@pytest.mark.usefixtures("each_way")
def test_a_copy_leaves_alone_what_the_library_holds(tmp_path: Path):
    """A pattern and a database cannot be copied, and nobody copies them here."""
    write(tmp_path, {"main": CLONED})
    command = [sys.executable, "-m", "carnelian", "run", "main.crn"]
    ran = subprocess.run(
        command, cwd=tmp_path, capture_output=True, encoding="utf-8", check=False, timeout=300
    )
    assert ran.returncode == 0, ran.stderr
    assert ran.stdout.split() == ["ab", "x", "7"]


@pytest.mark.usefixtures("each_way")
def test_python_copies_the_classes_that_it_has(tmp_path: Path):
    """The file uses a pattern and a database beside them."""
    write(tmp_path, {"words": EXPORTED})
    assert used(tmp_path, USE) == ["ab x 2"]
