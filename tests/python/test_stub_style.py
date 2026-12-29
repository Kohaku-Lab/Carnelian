"""The checked-in Python interface files obey the project's own format and lint rules."""

import subprocess
import sys
import tempfile
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]


def test_exponents_in_unformatted_sources_and_empty_exports():
    """Normalize raw exponents and avoid adding blank lines to a header-only file."""
    body = "def scale(x: float = 1E5, y: float = 2E+6) -> float:\n    return x + y\n"
    with tempfile.TemporaryDirectory() as folder:
        source = Path(folder) / "floats.crn"
        command = [sys.executable, "-m", "carnelian", "stubs", str(source)]
        source.write_text(body, encoding="utf-8")
        empty = subprocess.check_output(command, text=True)

        source.write_text("export scale to python\n\n" + body, encoding="utf-8")
        stub = subprocess.check_output(command, text=True)

    assert empty.startswith("# Made by Carnelian") and empty.count("\n") == 1
    assert stub.endswith("def scale(x: float = 1e5, y: float = 2e6) -> float: ...\n")


@pytest.mark.parametrize("tool", [["black", "--check"], ["ruff", "check"]])
def test_generated_stubs_are_ready_to_use(tool: list[str]):
    """Pass explicit file names even where a directory walk skips generated files."""
    files = sorted((ROOT / "tests/corpus/python").glob("*/expected.pyi"))
    assert files
    files.append(ROOT / "tests/projects/rust_python/src/leaderboard/_rs.pyi")
    command = [sys.executable, "-m", *tool, "--config", "pyproject.toml", *files]
    subprocess.run(command, cwd=ROOT, check=True)
