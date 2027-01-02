"""What is seen from two sides changes on both, as in Python."""

import contextlib
import io
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import pytest
from as_python import as_python
from crates import build, to_rust
from sharing_programs import ORDINARY, SHARED
from test_run import run

PROGRAMS = {**SHARED, **ORDINARY}

# These need a word more, or another name, and what the compiler says about that.
WRONG = {
    "popping the new row exposes the shared row again": "say so in the first line: mutable base",
    "the first row is not the new last row": "say so in the first line: mutable base",
    "a loop takes a name that is needed": "use another name: for one in",
    "functions that take what they are given": "give it a new value first",
    "a trait changes what it was given before": "say so in the first line: mutable first",
}
ARGS = {
    "base: list[list[int]]": ["[[1], [2]]"],
    "i: int": ["0", "1"],
    "reset: bool": ["True", "False"],
}


def written(text: str) -> Path:
    """A file with a program."""
    folder = Path(tempfile.gettempdir()) / "carnelian-sharing"
    folder.mkdir(exist_ok=True)
    source = folder / "main.crn"
    source.write_text(text, encoding="utf-8")
    return source


def with_main(text: str) -> str:
    """A program that writes what `run` gives, for each value of its parameter."""
    params = re.search(r"^def run\((.*)\)", text, re.MULTILINE)[1]
    calls = [f"    print(run({value}))" for value in ARGS.get(params, [""])]
    return "\n".join([text, "", "def main():", *calls, ""])


def test_two_sides_see_the_same_as_in_python():
    texts = [with_main(text) for name, text in PROGRAMS.items() if name not in WRONG]
    use = "\nfn main() {\n    made::main();\n}\n"
    programs = {
        f"s{at}": f"#[allow(dead_code)]\nmod made {{\n{to_rust(written(text))}}}\n{use}"
        for at, text in enumerate(texts)
    }

    for (name, binary), text in zip(build("sharing", programs).items(), texts, strict=True):
        ran = subprocess.run([binary], capture_output=True, encoding="utf-8", check=False)
        assert ran.returncode == 0, f"{name}: {ran.stderr}{text}"

        said = io.StringIO()
        with contextlib.redirect_stdout(said):
            as_python(text).main()
        assert ran.stdout.splitlines() == said.getvalue().splitlines(), text


@pytest.mark.parametrize("name", WRONG)
def test_what_would_surprise_is_refused_with_a_repair(name: str):
    source = written(PROGRAMS[name])
    command = [sys.executable, "-m", "carnelian", "check", str(source)]
    ran = subprocess.run(command, capture_output=True, encoding="utf-8", check=False)

    assert ran.returncode != 0
    assert WRONG[name] in ran.stderr


STORAGE = """class Bag:
    values: list[str]

    def edit(mutable self):
        self.values.append("x")


def store(mutable bags: list[Bag], params: list[str]):
    item = Bag(params)
    bags.append(item)


"""

USE = """def use(values: list[str]):
    bags: list[Bag] = []
    store(bags, values)
    item = bags[0]
    item.edit()


def main():
    values = ["a"]
    use(values)
    print(len(values))
"""


def test_report_the_shared_value_and_where_to_copy_it(tmp_path: Path):
    """The list in an object can be the caller's list, not the object itself."""
    source = STORAGE + USE
    status, _, error = run(tmp_path, source)
    assert status == 1 and "`item` and `values` may share a value of type `list[str]`" in error
    assert "store a copy on line 9: clone(params)" in error
    assert "mutable values" not in error and "clone(item)" not in error
    fixed = source.replace("Bag(params)", "Bag(clone(params))")
    assert run(tmp_path, fixed) == (0, "1\n", "")


def test_no_line_from_another_file(tmp_path: Path):
    """Keep the general advice when the insertion is outside the current source file."""
    (tmp_path / "helper.crn").write_text(STORAGE, encoding="utf-8")
    status, _, error = run(tmp_path, "from .helper import Bag, store\n\n" + USE)
    assert status == 1 and "may share a value of type `list[str]`" in error
    assert "mutable values: list[str]" in error and "own = clone(item)" in error
    assert "store a copy on line" not in error


@pytest.mark.parametrize(
    "insert,copy_line",
    [
        ("rows = [values]", 2),
        ("rows = {0: values}", 2),
        ("rows: list[list[str]] = []\n    rows.append(values)", 3),
        ("rows: list[list[str]] = [[]]\n    rows[0] = values", 3),
        ("rows = [\n        values\n    ]", 3),
    ],
)
def test_copy_at_the_insertion(tmp_path: Path, insert: str, copy_line: int):
    """The suggestion uses the name available at insertion rather than a later alias."""
    source = f"""def use(values: list[str]):
    {insert}
    row = rows[0]
    row.append("x")


def main():
    use(["a"])
"""
    status, _, error = run(tmp_path, source)
    assert status == 1 and f"store a copy on line {copy_line}: clone(values)" in error, error
    fixed = source.replace(insert, insert.replace("values", "clone(values)"))
    assert run(tmp_path, fixed) == (0, "", "")
