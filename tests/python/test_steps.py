"""Programs in `tests/corpus/steps`, made by their steps: Python and Rust print the same."""

import asyncio
import contextlib
import io
import os
import subprocess
import sys
from pathlib import Path

import pytest
from as_python import as_python

STEPS = Path(__file__).resolve().parents[1] / "corpus" / "steps"
PROGRAMS = [
    one for one in sorted(STEPS.glob("*.crn")) if "def main():" in one.read_text(encoding="utf-8")
]


@pytest.mark.parametrize("program", PROGRAMS, ids=lambda program: program.stem)
def test_it_prints_what_python_prints(program: Path, fixed_folder: Path):
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", program],
        capture_output=True,
        encoding="utf-8",
        env={**os.environ, "CARNELIAN_STEPS": "1"},
        cwd=fixed_folder,
        check=False,
    )

    said = io.StringIO()
    with contextlib.redirect_stdout(said):
        done = as_python(program.read_text(encoding="utf-8")).main()
        if done is not None:
            asyncio.run(done)
    assert ran.returncode == 0, ran.stderr
    assert len(ran.stdout.splitlines()) > 1
    assert ran.stdout.splitlines() == said.getvalue().splitlines()
