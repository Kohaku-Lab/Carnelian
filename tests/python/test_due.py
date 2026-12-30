"""Programs in `tests/corpus/due`: known mistakes, which move to `both` when they are repaired."""

import contextlib
import io
import os
import subprocess
from pathlib import Path

import pytest
from as_python import as_python
from crates import build, standalone

DUE = Path(__file__).resolve().parents[1] / "corpus" / "due"
PROGRAMS = sorted(DUE.glob("*.crn"))
STEPS = os.getenv("CARNELIAN_STEPS") == "1"


@pytest.mark.xfail(not STEPS, strict=True, reason="BUG: waits for the steps in place of `lower`")
@pytest.mark.parametrize("program", PROGRAMS, ids=lambda program: program.stem)
def test_what_is_due(program: Path):
    rust = (
        f"#[allow(dead_code)]\nmod made {{\n{standalone(program)}}}\nfn main() {{ made::main() }}\n"
    )
    path = build(f"due-{program.stem}", {program.stem: rust})[program.stem]
    ran = subprocess.run([path], capture_output=True, encoding="utf-8", check=False)

    said = io.StringIO()
    with contextlib.redirect_stdout(said):
        as_python(program.read_text(encoding="utf-8")).main()
    assert ran.stdout.splitlines() == said.getvalue().splitlines()
