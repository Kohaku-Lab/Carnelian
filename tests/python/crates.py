"""Rust programs and extension modules made from `.crn` files."""

import importlib.util
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from types import ModuleType

LIBRARY = (Path(__file__).resolve().parents[2] / "src" / "carnelian-std").as_posix()

MANIFEST = f"""
[package]
name = "made"
version = "0.0.0"
edition = "2021"

[workspace]

[dependencies]
carnelian-std = {{ path = "{LIBRARY}" }}
regex = "1"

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

    target = cargo_build(folder, "--keep-going")
    suffix = ".exe" if os.name == "nt" else ""
    return {program: target / f"{program}{suffix}" for program in programs}


def cargo_build(folder: Path, *options: str) -> Path:
    """Builds a project and gives the folder of what it made. A warning is an error."""
    target = folder / "target"
    env = os.environ | {
        "RUSTFLAGS": "-Dwarnings",
        "CARGO_TARGET_DIR": str(target),
        "PYO3_PYTHON": sys.executable,
    }

    built = subprocess.run(
        ["cargo", "build", "--quiet", *options],
        cwd=folder,
        env=env,
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    assert built.returncode == 0, built.stderr[:20000]
    return target / ("release" if "--release" in options else "debug")


EXTENSION = """
[lib]
name = "{name}"
crate-type = ["cdylib"]

[features]
python = ["dep:pyo3"]

[dependencies.pyo3]
version = "0.30"
features = ["extension-module", "abi3-py310"]
optional = true
"""

ENTRY = """
#[cfg(feature = "python")]
#[pyo3::pymodule]
fn {name}(module: &pyo3::Bound<'_, pyo3::types::PyModule>) -> pyo3::PyResult<()> {{
{others}    made::python::add_to(module)
}}
"""


def build_extension(name: str, rust: str, is_fast: bool = False, **others: str) -> ModuleType:
    """Builds the Rust of a file as the extension module `name`, and imports it.

    `others` are the files beside it. One that `is_fast` takes longer to build.
    """
    folder = Path(tempfile.gettempdir()) / f"carnelian-{name}"
    (folder / "src").mkdir(parents=True, exist_ok=True)

    manifest = MANIFEST + EXTENSION.format(name=name)
    (folder / "Cargo.toml").write_text(manifest, encoding="utf-8")
    beside = "".join(f"pub mod {one} {{\n{text}}}\n" for one, text in others.items())
    calls = "".join(f"    {one}::python::add_to(module)?;\n" for one in others)
    entry = ENTRY.format(name=name, others=calls)
    source = f"pub mod made {{\n{rust}}}\n{beside}{entry}"
    (folder / "src" / "lib.rs").write_text(source, encoding="utf-8")

    # Without its feature it is Rust alone, and with it Python can import it.
    cargo_build(folder)
    options = ["--release"] if is_fast else []
    target = cargo_build(folder, "--features", "python", *options)

    library = {"nt": f"{name}.dll"}.get(os.name, f"lib{name}.so")
    if sys.platform == "darwin":
        library = f"lib{name}.dylib"
    suffix = ".pyd" if os.name == "nt" else ".abi3.so"
    place = Path(tempfile.mkdtemp()) / f"{name}{suffix}"
    shutil.copy(target / library, place)

    spec = importlib.util.spec_from_file_location(name, place)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module
