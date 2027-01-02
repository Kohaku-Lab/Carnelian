"""Carnelian: a statically typed language that reads like Python and compiles to Rust."""

from carnelian._rs import VERSION as __version__
from carnelian.compiling.background import compile
from carnelian.importing import allow_imports

__all__ = ["__version__", "allow_imports", "compile"]
