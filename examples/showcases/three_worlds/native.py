"""Builds the extension module with cargo and imports it, so that nothing has to be installed."""

import importlib
import importlib.machinery
import importlib.util
import json
import os
import subprocess
import sys
from pathlib import Path
from types import ModuleType

PROJECT = Path(__file__).resolve().parent
NAME = "three_worlds._rs"


def build(project: Path) -> Path:
    """Builds the library of a project for this Python, and gives the file that cargo made."""
    command = ["cargo", "build", "--quiet", "--lib", "--features", "python"]
    built = subprocess.run(
        [*command, "--message-format=json-render-diagnostics"],
        cwd=project,
        env=os.environ | {"PYO3_PYTHON": sys.executable},
        stdout=subprocess.PIPE,
        encoding="utf-8",
        check=False,
    )
    if built.returncode != 0:
        raise SystemExit("cargo could not build the extension module")

    # Cargo names every file that it made, wherever its target folder is.
    said = [json.loads(line) for line in built.stdout.splitlines() if line.startswith("{")]
    made = [one for one in said if one.get("target", {}).get("name") == "_rs"]
    files = [Path(file) for one in made for file in one.get("filenames", [])]
    return next(file for file in files if file.suffix in {".so", ".dylib", ".dll"})


def load(project: Path = PROJECT) -> ModuleType:
    """The package `three_worlds` of a project, around the extension module that was just built."""
    library = str(build(project))
    loader = importlib.machinery.ExtensionFileLoader(NAME, library)
    spec = importlib.util.spec_from_file_location(NAME, library, loader=loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)

    # The package finds its `_rs` here, as it would find one that maturin put beside it.
    sys.modules[NAME] = module
    sys.path.insert(0, str(project / "python"))
    return importlib.import_module("three_worlds")
