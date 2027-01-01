"""Importing `.crn` files as if they were Python."""

import importlib.util
import sys
import threading
from importlib.abc import Loader
from importlib.machinery import (
    BYTECODE_SUFFIXES,
    EXTENSION_SUFFIXES,
    SOURCE_SUFFIXES,
    ExtensionFileLoader,
    FileFinder,
    ModuleSpec,
    SourceFileLoader,
    SourcelessFileLoader,
)
from pathlib import Path
from types import ModuleType

from carnelian._rs import extension

# What each file became. A file is built once, so that its classes are the same for everybody.
_loaded: dict[Path, ModuleType] = {}
_lock = threading.RLock()
_is_allowed = False


class CarnelianLoader(Loader):
    """Builds a `.crn` file, unless that was done since it changed, and loads it."""

    def __init__(self, name: str, path: str):
        self.name = name
        self.path = path

    def create_module(self, spec: ModuleSpec) -> None:
        """Python makes the module."""

    def exec_module(self, module: ModuleType):
        """Gives the module what the file exports."""
        file = Path(self.path).resolve()
        with _lock:
            if file not in _loaded:
                _load(file, self.name)
            made = vars(_loaded[file])

        names = {name: value for name, value in made.items() if not name.startswith("__")}
        vars(module).update(names, __doc__=made["__doc__"])


def allow_imports():
    """Lets `import shop` find `shop.crn` from here on, where Python would find `shop.py`.

    A file is compiled when it is imported for the first time and when it changed. That needs cargo.
    """
    global _is_allowed
    if _is_allowed:
        return
    _is_allowed = True

    # The kinds of files that Python knows come first, as always.
    kinds = [
        (ExtensionFileLoader, EXTENSION_SUFFIXES),
        (SourceFileLoader, SOURCE_SUFFIXES),
        (SourcelessFileLoader, BYTECODE_SUFFIXES),
        (CarnelianLoader, [".crn"]),
    ]
    sys.path_hooks.insert(0, FileFinder.path_hook(*kinds))
    sys.path_importer_cache.clear()


def _load(file: Path, name: str):
    """Builds and loads a file together with those that take names from it or give it some."""
    # They are looked for in the whole package, or else in the folder of the file.
    above = name.count(".")
    root = str(file.parents[above - 1]) if above else None
    try:
        library, inner, parts = extension(str(file), root, sys.executable)
    except ImportError as error:
        raise ImportError(f"cannot import {file}: {error}", name=name, path=str(file)) from None

    early = [Path(path).name for path, _ in parts if Path(path) in _loaded]
    if early:
        message = f"{early[0]} was imported before {file.name}, which uses it: import {name} first"
        raise ImportError(message, name=name, path=str(file))

    spec = importlib.util.spec_from_file_location(inner, library)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)

    # The folder that Python looks for `name` in.
    package = file.stem == "__init__"
    top = file.parents[above + 1 if package else above]
    for path, part in parts:
        made = getattr(module, part)
        _name(made, Path(path), top)
        _loaded[Path(path)] = made


def _name(made: ModuleType, file: Path, top: Path):
    """Names the module that all exports of a file can be imported from."""
    if not file.is_relative_to(top):
        return
    names = file.relative_to(top).with_suffix("").parts
    name = ".".join(names[:-1] if names[-1] == "__init__" else names)

    made.__name__ = name
    for one in vars(made).values():
        if hasattr(one, "__module__"):
            one.__module__ = name
        # The classes of variants stand in their enum.
        if isinstance(one, type):
            below = (kind for kind in vars(one).values() if isinstance(kind, one | type))
            for kind in below:
                kind = kind if isinstance(kind, type) else type(kind)
                if kind.__base__ is one:
                    kind.__module__ = name
