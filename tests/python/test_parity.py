"""One source, two languages: Python runs a `.crn` file as it is, and the Rust of it agrees."""

import runpy
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path
from random import Random
from types import SimpleNamespace

import pytest

CORPUS = Path(__file__).resolve().parents[1] / "corpus" / "parity"
CASES = 2000


def as_python(source: str) -> SimpleNamespace:
    """The names of a program that Python runs. Classes get what the language gives them."""
    names: dict[str, object] = {}
    exec("from __future__ import annotations\n" + source, names)

    classes = {name: dataclass(one) for name, one in names.items() if isinstance(one, type)}
    return SimpleNamespace(**names | classes)


def as_rust(case: Path, folder: Path) -> Path:
    """The program of a case, built around its `use.rs`."""
    command = [sys.executable, "-m", "carnelian", "build", str(case / "main.crn")]
    made = subprocess.run(command, capture_output=True, encoding="utf-8", check=False)
    assert made.returncode == 0, made.stderr

    source, binary = folder / "main.rs", folder / "main.exe"
    use = (case / "use.rs").read_text(encoding="utf-8")
    source.write_text(f"mod made {{\n{made.stdout}}}\n{use}", encoding="utf-8")

    rustc = ["rustc", "--edition=2021", "-Dwarnings", "-o", str(binary), str(source)]
    built = subprocess.run(rustc, capture_output=True, encoding="utf-8", check=False)
    assert built.returncode == 0, built.stderr
    return binary


@pytest.mark.parametrize("case", sorted(CORPUS.iterdir()), ids=lambda case: case.name)
def test_python_and_rust_give_the_same(case: Path):
    cases = SimpleNamespace(**runpy.run_path(str(case / "cases.py")))
    random = Random(case.name)
    lines = [cases.line(random) for _ in range(CASES)]

    with tempfile.TemporaryDirectory() as folder:
        ran = subprocess.run(
            [as_rust(case, Path(folder))],
            input="\n".join(lines),
            capture_output=True,
            encoding="utf-8",
            check=False,
        )
    assert ran.returncode == 0, ran.stderr

    program = as_python((case / "main.crn").read_text(encoding="utf-8"))
    given = ran.stdout.splitlines()
    assert len(given) == CASES
    for line, rust in zip(lines, given, strict=True):
        assert rust == cases.answer(program, line), line
