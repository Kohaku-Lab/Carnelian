"""One source, two languages: Python runs a `.crn` file, and the Rust of it agrees."""

import runpy
import subprocess
from pathlib import Path
from types import SimpleNamespace

import pytest
from as_python import as_python
from crates import build, to_rust

CORPUS = Path(__file__).resolve().parents[1] / "corpus" / "parity"
FOLDERS = sorted(CORPUS.iterdir())


@pytest.fixture(scope="module")
def binaries() -> dict[str, Path]:
    """The program of each case, built around its `use.rs`."""
    programs = {}
    for case in FOLDERS:
        use = (case / "use.rs").read_text(encoding="utf-8")
        programs[case.name] = f"mod made {{\n{to_rust(case / 'main.crn')}}}\n{use}"
    return build("parity", programs)


@pytest.mark.parametrize("case", FOLDERS, ids=lambda case: case.name)
def test_python_and_rust_give_the_same(case: Path, binaries: dict[str, Path]):
    cases = SimpleNamespace(**runpy.run_path(str(case / "cases.py")))
    lines = cases.lines()
    assert len(lines) >= 30

    ran = subprocess.run(
        [binaries[case.name]],
        input="\n".join(lines),
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    assert ran.returncode == 0, ran.stderr

    program = as_python((case / "main.crn").read_text(encoding="utf-8"))
    given = ran.stdout.splitlines()
    for line, rust in zip(lines, given, strict=True):
        assert rust == cases.answer(program, line), line
