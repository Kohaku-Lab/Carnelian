"""Rust programs made from `.crn` files, all in one project."""

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

MANIFEST = """
[package]
name = "made"
version = "0.0.0"
edition = "2021"

[workspace]

[dependencies]
indexmap = "2"

[profile.dev]
debug = false
"""


def to_rust(source: Path) -> str:
    """The Rust of a `.crn` file."""
    command = [sys.executable, "-m", "carnelian", "build", str(source)]
    made = subprocess.run(command, capture_output=True, encoding="utf-8", check=False)
    assert made.returncode == 0, made.stderr
    return made.stdout


def build(name: str, programs: dict[str, str]) -> dict[str, Path]:
    """Builds programs, given as Rust, and gives the binary of each. A warning is an error."""
    folder = Path(tempfile.gettempdir()) / f"carnelian-{name}"
    sources = folder / "src" / "bin"
    shutil.rmtree(sources, ignore_errors=True)
    sources.mkdir(parents=True)

    (folder / "Cargo.toml").write_text(MANIFEST, encoding="utf-8")
    for program, rust in programs.items():
        (sources / f"{program}.rs").write_text(rust, encoding="utf-8")

    target = folder / "target"
    env = os.environ | {"RUSTFLAGS": "-Dwarnings", "CARGO_TARGET_DIR": str(target)}
    built = subprocess.run(
        ["cargo", "build", "--quiet", "--keep-going"],
        cwd=folder,
        env=env,
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    assert built.returncode == 0, built.stderr[:20000]

    suffix = ".exe" if os.name == "nt" else ""
    return {program: target / "debug" / f"{program}{suffix}" for program in programs}
