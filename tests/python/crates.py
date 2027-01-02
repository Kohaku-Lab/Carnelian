"""Rust programs and extension modules made from `.crn` files.

All of them are built in one folder, so that each crate that they use is built once, and only what
changed is built again the next time.
"""

import importlib.util
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from types import ModuleType

if sys.platform == "win32":
    import _winapi


def link(there: Path, here: Path):
    """Makes `here` another name of a folder. On Windows everybody may make a junction."""
    if sys.platform == "win32":
        _winapi.CreateJunction(str(there), str(here))
    else:
        here.symlink_to(there, target_is_directory=True)


def place() -> Path:
    """The folder of all that is built. With `pytest -n` each process has a folder of its own.

    What the compiler found out about crates is for all of them.
    """
    worker = os.environ.get("PYTEST_XDIST_WORKER")
    if worker is not None:
        known = Path(tempfile.gettempdir()) / "carnelian-crates"
        known.mkdir(exist_ok=True)
        folder = Path(tempfile.gettempdir()) / "carnelian-workers" / worker
        folder.mkdir(parents=True, exist_ok=True)
        if not (folder / known.name).exists():
            link(known, folder / known.name)
        tempfile.tempdir = str(folder)
        os.environ.update(dict.fromkeys(("TMPDIR", "TEMP", "TMP"), str(folder)))
    return Path(tempfile.gettempdir()) / "carnelian-tests"


def alike():
    """Has every build of this process ask for the same: with other settings a crate is built again.

    A warning is an error, but for three that what is generated still gives in a few programs.
    The lines stay known, for the text of a program that stops.
    """
    flags = "-Dwarnings -Anon_snake_case -Aunused_imports -Aunused_parens"
    if sys.platform == "darwin":
        # An extension module finds Python when Python loads it. `maturin` says the same.
        flags += " -Clink-arg=-undefined -Clink-arg=dynamic_lookup"
    os.environ.update(RUSTFLAGS=flags, CARGO_PROFILE_DEV_DEBUG="line-tables-only")


TARGET = place()
alike()
ROOT = Path(__file__).resolve().parents[2]
LIBRARY = (ROOT / "src" / "carnelian-std").as_posix()

MANIFEST = f"""
[package]
name = "made-NAME"
version = "0.0.0"
edition = "2021"

[workspace]

[dependencies]
carnelian-std = {{ path = "{LIBRARY}", features = ["own"] }}
regex = "1"
tokio = {{ version = "1", features = ["rt", "time", "net"] }}
"""


def to_rust(source: Path) -> str:
    """The Rust of a `.crn` file."""
    command = [sys.executable, "-m", "carnelian", "build", str(source)]
    made = subprocess.run(command, capture_output=True, encoding="utf-8", check=False)
    assert made.returncode == 0, made.stderr
    return made.stdout


def renew(file: Path, text: str):
    """Writes a file, unless it has this text already: cargo builds again what is newer."""
    if not file.exists() or file.read_text(encoding="utf-8") != text:
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text, encoding="utf-8")


def build(name: str, programs: dict[str, str]) -> dict[str, Path]:
    """Builds programs, given as Rust, and gives the binary of each. A warning is an error."""
    folder = TARGET / name
    sources = folder / "src" / "bin"
    renew(folder / "Cargo.toml", MANIFEST.replace("NAME", name))

    # All that is built lies in one folder, where another test may have a program of the same name.
    files = {program: f"{name}-{program}" for program in programs}
    for program, rust in programs.items():
        renew(sources / f"{files[program]}.rs", rust)
    for old in sources.glob("*.rs"):
        if old.stem not in files.values():
            old.unlink()

    target = cargo_build(folder, "--keep-going")
    suffix = ".exe" if os.name == "nt" else ""
    return {program: target / f"{file}{suffix}" for program, file in files.items()}


def standalone(source: Path) -> str:
    """Compile a single-file case without scanning unrelated projects for subclasses."""
    local = TARGET / "standalone" / source.parent.name / source.stem / source.name
    local.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, local)
    return to_rust(local)


def build_group(name: str, programs: dict[str, str]) -> Path:
    """One binary for the group, with a named Rust source file for each case's diagnostics."""
    folder = TARGET / name
    src = folder / "src"
    renew(folder / "Cargo.toml", MANIFEST.replace("NAME", name))
    modules = []
    arms = []
    for case, rust in programs.items():
        module = f"case_{case}"
        renew(src / f"{module}.rs", rust + "\npub(super) fn run_case() { main() }\n")
        modules.append(f"pub mod {module};")
        arms.append(f'        "{case}" => {module}::run_case(),')

    main = [
        *modules,
        "fn main() {",
        '    match std::env::args().nth(1).expect("case name").as_str() {',
        *arms,
        '        other => panic!("unknown case: {other}"),',
        "    }",
        "}",
    ]
    renew(src / "main.rs", "\n".join(main) + "\n")
    target = cargo_build(folder, "--bin", f"made-{name}")
    return target / (f"made-{name}" + (".exe" if os.name == "nt" else ""))


def environment() -> dict[str, str]:
    """What cargo is told in every test."""
    return os.environ | {"PYO3_PYTHON": sys.executable, "CARGO_TERM_COLOR": "never"}


def into_target(command: list[str]) -> list[str]:
    """Has cargo and maturin put what they compile into the one folder. Another command stays.

    As the variable `CARGO_TARGET_DIR` it would differ between processes, and `sccache` would take
    what another one compiled for something else.
    """
    tools = [at for at, word in enumerate(command[:-1]) if word in {"cargo", "maturin"}]
    after = tools[0] + 2 if tools else 0
    if not tools or command[after - 1] not in {"build", "check", "clippy", "run", "test"}:
        return command
    if "--version" in command:
        return command
    return [*command[:after], "--target-dir", str(TARGET / "target"), *command[after:]]


def cargo_build(folder: Path, *options: str) -> Path:
    """Builds a project and gives the folder of what it made. A warning is an error."""
    built = subprocess.run(
        into_target(["cargo", "build", "--quiet", *options]),
        cwd=folder,
        env=environment(),
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    assert built.returncode == 0, built.stderr[:20000]
    return TARGET / "target" / ("release" if "--release" in options else "debug")


EXTENSION = """
[lib]
name = "{name}"
crate-type = ["cdylib"]

[features]
python = ["dep:pyo3", "carnelian-std/python"]

[dependencies.pyo3]
version = "0.30"
features = ["extension-module", "abi3-py311"]
optional = true
"""

ENTRY = """
#[cfg(feature = "python")]
#[pyo3::pymodule]
fn {name}(module: &pyo3::Bound<'_, pyo3::types::PyModule>) -> pyo3::PyResult<()> {{
{others}    made::python::add_to(module)
}}
"""


def build_without_python(name: str):
    """Builds the Rust of an extension as a project has it that asks for no feature."""
    cargo_build(TARGET / name)


def build_extension(name: str, rust: str, is_fast: bool = False, **others: str) -> ModuleType:
    """Builds the Rust of a file as the extension module `name`, and imports it.

    `others` are the files beside it. One that `is_fast` takes longer to build.
    """
    folder = TARGET / name
    renew(folder / "Cargo.toml", MANIFEST.replace("NAME", name) + EXTENSION.format(name=name))
    beside = "".join(f"pub mod {one} {{\n{text}}}\n" for one, text in others.items())
    calls = "".join(f"    {one}::python::add_to(module)?;\n" for one in others)
    entry = ENTRY.format(name=name, others=calls)
    source = f"pub mod made {{\n{rust}}}\n{beside}{entry}"
    renew(folder / "src" / "lib.rs", source)

    return load_extension(folder, name, *(["--release"] if is_fast else []))


def load_extension(folder: Path, name: str, *options: str) -> ModuleType:
    """Builds a project that is an extension, and imports it."""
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
