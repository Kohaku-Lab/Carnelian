"""Programs in `tests/corpus/both`: Python and the Rust of each print the same."""

import contextlib
import io
import subprocess
from pathlib import Path

import pytest
from as_python import as_python
from crates import build, to_rust

BOTH = Path(__file__).resolve().parents[1] / "corpus" / "both"
PROGRAMS = sorted(BOTH.glob("*.crn"))


@pytest.fixture(scope="module")
def binaries() -> dict[str, Path]:
    """Each program, with a `main.rs` that calls its `main`."""
    main = "\nfn main() {\n    made::main()\n}\n"
    programs = {
        program.stem: f"#[allow(dead_code)]\nmod made {{\n{to_rust(program)}}}\n{main}"
        for program in PROGRAMS
    }
    return build("both", programs)


@pytest.mark.parametrize("program", PROGRAMS, ids=lambda program: program.stem)
def test_python_and_rust_print_the_same(program: Path, binaries: dict[str, Path]):
    ran = subprocess.run([binaries[program.stem]], capture_output=True, encoding="utf-8")
    assert ran.returncode == 0, ran.stderr

    said = io.StringIO()
    with contextlib.redirect_stdout(said):
        as_python(program.read_text(encoding="utf-8")).main()
    assert ran.stdout.splitlines() == said.getvalue().splitlines()
    assert ran.stdout.count("\n") > 5
