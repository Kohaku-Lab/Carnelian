"""The installed package: one version, one command, and a stub that tells the truth."""

import ast
import subprocess
import sys
from importlib.metadata import version
from pathlib import Path

import carnelian
from carnelian import _rs

STUB = Path(__file__).resolve().parents[2] / "src" / "carnelian" / "_rs.pyi"


def command(*args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, "-m", "carnelian", *args], capture_output=True, text=True, check=False
    )


def stub_names(source: str) -> set[str]:
    """Top-level names a stub declares."""
    names = set()
    for node in ast.parse(source).body:
        match node:
            case ast.FunctionDef(name=name) | ast.ClassDef(name=name):
                names.add(name)
            case ast.AnnAssign(target=ast.Name(id=name)):
                names.add(name)
    return names


def test_the_package_and_the_compiler_have_one_version():
    assert carnelian.__version__ == version("carnelian-lang")


def test_the_command_runs_the_compiler():
    ran = command("--version")
    assert (ran.returncode, ran.stdout.strip()) == (0, f"carnelian {carnelian.__version__}")


def test_the_command_gives_the_exit_code_of_a_failure():
    ran = command("biuld")
    assert ran.returncode == 2
    assert "biuld" in ran.stderr


def test_the_stub_declares_what_the_extension_exports():
    exported = {name for name in dir(_rs) if not name.startswith("__")}
    assert stub_names(STUB.read_text(encoding="utf-8")) == exported
