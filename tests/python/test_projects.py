"""Whole projects that use Carnelian as a user does."""

import os
import shutil
import subprocess
import sys
import tempfile
import zipfile
from collections.abc import Iterator
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
PROJECTS = ROOT / "tests" / "projects"
TARGET = Path(tempfile.gettempdir()) / "carnelian-projects"


@pytest.fixture
def folder() -> Iterator[Path]:
    """An empty folder that is gone after the test."""
    with tempfile.TemporaryDirectory() as made:
        yield Path(made)


def run(*command: str | Path, at: Path, **more: str) -> subprocess.CompletedProcess:
    """Runs a command in a folder, with some more variables around it."""
    target = str(TARGET / at.name)
    env = os.environ | {"CARGO_TARGET_DIR": target, "PYO3_PYTHON": sys.executable} | more
    return subprocess.run(
        [str(part) for part in command],
        cwd=at,
        env=env,
        capture_output=True,
        encoding="utf-8",
        check=False,
    )


def copy(name: str, folder: Path) -> Path:
    """A project that can be changed."""
    project = folder / name
    ignored = shutil.ignore_patterns("Cargo.lock")
    # A plain copy is newer than what was built before.
    shutil.copytree(PROJECTS / name, project, ignore=ignored, copy_function=shutil.copy)

    manifest = project / "Cargo.toml"
    text = manifest.read_text(encoding="utf-8")
    assert '"../../.."' in text
    manifest.write_text(text.replace("../../..", ROOT.as_posix()), encoding="utf-8")
    return project


def change(file: Path, old: str, new: str):
    """Changes one place in a file."""
    text = file.read_text(encoding="utf-8")
    assert text.count(old) == 1
    file.write_text(text.replace(old, new), encoding="utf-8")


def test_a_cargo_project_uses_modules():
    tested = run("cargo", "test", "--quiet", at=PROJECTS / "rust_only", RUSTFLAGS="-Dwarnings")
    assert tested.returncode == 0, tested.stdout + tested.stderr
    assert "2 passed" in tested.stdout


def test_a_project_takes_what_it_needs_from_crates(folder: Path):
    project = PROJECTS / "crate_user"
    tested = run("cargo", "test", "--quiet", at=project, RUSTFLAGS="-Dwarnings")
    assert tested.returncode == 0, tested.stdout + tested.stderr
    assert "3 passed" in tested.stdout

    # The project says which crates there are.
    project = copy("crate_user", folder)
    change(project / "src/words.crn", "rust.regex", "rust.rand")
    built = run("cargo", "check", "--quiet", at=project)
    assert built.returncode != 0
    assert "src/words.crn:3:11: name: this project does not use the crate `rand`" in built.stderr
    assert "cargo add rand" in built.stderr


def test_a_wheel_is_built_and_used(folder: Path):
    project = PROJECTS / "rust_python"
    built = run(sys.executable, "-m", "maturin", "build", "--out", folder / "made", at=project)
    assert built.returncode == 0, built.stdout + built.stderr

    [wheel] = (folder / "made").glob("*.whl")
    with zipfile.ZipFile(wheel) as packed:
        names = packed.namelist()
        packed.extractall(folder / "installed")
    assert {"leaderboard/_rs.pyi", "leaderboard/py.typed"} <= set(names)

    tested = run(
        *(sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider", "tests"),
        at=project,
        PYTHONPATH=str(folder / "installed"),
    )
    assert "3 passed" in tested.stdout, tested.stdout + tested.stderr


def test_the_stub_is_that_of_today():
    project = PROJECTS / "rust_python"
    source = "src/leaderboard-rust/rank.crn"
    made = run(sys.executable, "-m", "carnelian", "stubs", source, at=project)
    assert made.returncode == 0, made.stderr

    stub = (project / "src/leaderboard/_rs.pyi").read_text(encoding="utf-8")
    assert stub == made.stdout


def test_a_mistake_ends_the_build_at_its_line(folder: Path):
    project = copy("rust_only", folder)
    change(project / "src/rank.crn", "counts.get(player.team, 0)", 'counts.get(player.team, "")')

    built = run("cargo", "check", "--quiet", at=project)
    assert built.returncode != 0
    assert "src/rank.crn:19:55: type:" in built.stderr, built.stderr


def test_an_error_of_rustc_is_at_the_line_of_the_program(folder: Path):
    project = copy("rust_only", folder)
    change(project / "src/rank.crn", "f64::max)", "f64::maximal)")

    checked = run(sys.executable, "-m", "carnelian", "cargo", "check", "-q", at=project)
    assert checked.returncode != 0
    assert "src/rank.crn:27:38: rust: no associated function" in checked.stderr, checked.stderr
    line = "27 |         points().fold(f64::MIN, f64::maximal)"
    assert line in checked.stderr
    assert "\x1b" not in checked.stderr and "--explain" not in checked.stderr


def test_a_new_file_is_seen(folder: Path):
    project = copy("rust_only", folder)
    assert run("cargo", "check", "-q", at=project).returncode == 0

    (project / "src/more.crn").write_text("def two() -> int:\n    return 2\n", encoding="utf-8")
    change(project / "src/lib.rs", "mod storage;", "mod storage;\npub use more::two;")
    checked = run("cargo", "check", "-q", at=project)
    assert checked.returncode == 0, checked.stderr


WRITES = """
use std::io::Write;

fn main() {
    println!("{}", r#"{"reason":"sold out"}"#);
    std::io::stdout().write_all(&[65, 255, 10, 66]).unwrap();
    std::process::exit(7);
}
"""


def test_what_a_program_writes_comes_through_as_it_is(folder: Path):
    project = copy("rust_only", folder)
    (project / "src/main.rs").write_text(WRITES, encoding="utf-8")

    env = os.environ | {"CARGO_TARGET_DIR": str(TARGET / "rust_only")}
    command = [sys.executable, "-m", "carnelian", "cargo", "run", "-q"]
    ran = subprocess.run(command, cwd=project, env=env, capture_output=True, check=False)
    assert ran.returncode == 7, ran.stderr
    assert ran.stdout == b'{"reason":"sold out"}\nA\xff\nB'
