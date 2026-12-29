"""Runs the three worlds one after the other: Rust, Python, and Rust without Carnelian."""

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

PROJECT = Path(__file__).resolve().parent
ROOT = PROJECT.parents[2]
CARNELIAN = ["cargo", "run", "--quiet", "--manifest-path", ROOT / "Cargo.toml", "--"]

# What is not part of the project, or belongs only where it is now.
LEFT_OUT = shutil.ignore_patterns("target", ".cargo", "__pycache__", "*.so", "*.pyd")


def title(text: str) -> None:
    """Prints a line above what follows."""
    print(f"\n\x1b[1m── {text} ──\x1b[0m", flush=True)


def run(*command: str | Path, at: Path, **more: str) -> str:
    """What a command prints. One that fails ends the showcase with what it says."""
    ran = subprocess.run(
        command,
        cwd=at,
        env=os.environ | {"PYTHONUTF8": "1"} | more,
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    if ran.returncode != 0:
        said = " ".join(str(part) for part in command)
        raise SystemExit(f"FAIL: {said}\n{ran.stdout}{ran.stderr}")
    return ran.stdout


def copy(folder: Path) -> Path:
    """A copy of the project that can be changed, and that still finds Carnelian."""
    project = folder / "three_worlds"
    shutil.copytree(PROJECT, project, ignore=LEFT_OUT)

    manifest = project / "Cargo.toml"
    text = manifest.read_text(encoding="utf-8")
    manifest.write_text(text.replace("../../..", ROOT.as_posix()), encoding="utf-8")
    return project


def check_is_gone(project: Path) -> None:
    """Stops when the Carnelian compiler build dependency still remains."""
    if (project / "build.rs").exists():
        raise SystemExit("FAIL: build.rs is still there")

    manifest = (project / "Cargo.toml").read_text(encoding="utf-8")
    if any(line.strip().startswith("carnelian =") for line in manifest.splitlines()):
        raise SystemExit("FAIL: Cargo.toml still has the Carnelian build dependency")

    for file in [project / "Cargo.lock", *project.rglob("*.rs"), *project.rglob("*.pyi")]:
        text = file.read_text(encoding="utf-8")
        if "carnelian::build" in text or "carnelian =" in text:
            raise SystemExit(f"FAIL: {file.name} still uses the Carnelian compiler")


def main() -> None:
    """Runs all three, and stops at the first thing that is not as it should be."""
    title("World 1: a Rust program that uses the crate regex")
    from_rust = run("cargo", "run", "--quiet", at=PROJECT)
    run("cargo", "test", "--quiet", at=PROJECT)
    print(from_rust + "cargo test: passed")

    title("World 2: a Python package")
    # Without what is installed, so that it is the module of this folder.
    demo = [sys.executable, "-S", "demo.py"]
    from_python = run(*demo, at=PROJECT)
    print(from_python, end="")

    # What editors read is what the compiler says now.
    written = (PROJECT / "python/three_worlds/_rs.pyi").read_text(encoding="utf-8")
    if run(*CARNELIAN, "stubs", "src/matcher.crn", at=PROJECT) != written:
        raise SystemExit("FAIL: _rs.pyi is not what `carnelian stubs` writes")
    print("_rs.pyi: is up to date")

    title("World 3: the same without Carnelian")
    with tempfile.TemporaryDirectory(prefix="three-worlds-") as folder:
        project = copy(Path(folder))
        print(run(*CARNELIAN, "eject", at=project))
        target = {"CARGO_TARGET_DIR": str(project / "target")}

        # Building writes the lock again, without what is no longer used.
        ejected = run("cargo", "run", "--quiet", at=project, **target)
        check_is_gone(project)
        run("cargo", "test", "--quiet", at=project, **target)
        if ejected != from_rust:
            raise SystemExit(f"FAIL: the ejected program prints something else\n{ejected}")
        print("cargo run: prints the same as in World 1\ncargo test: passed")

        if run(*demo, at=project, **target) != from_python:
            raise SystemExit("FAIL: the ejected module does something else in Python")
        print("demo.py: prints the same as in World 2")

    title("All three worlds work")


if __name__ == "__main__":
    main()
