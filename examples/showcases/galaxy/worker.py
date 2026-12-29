"""Runs `galaxy.crn` in a process of its own, as plain Python or compiled."""

import importlib
import math
import struct
import sys
import time
import types
from pathlib import Path

import carnelian

HERE = Path(__file__).resolve().parent
WIDTH, HEIGHT, STARS = 440, 500, 24_000

# Start again or not, pull or not, where the black hole is, and how long the step is.
REQUEST = struct.Struct("<??ddd")
ANSWER = struct.Struct("<d")
SIZE = WIDTH * HEIGHT * 3


def as_python() -> types.SimpleNamespace:
    """The file as Python runs it: a few words are left out, and nothing is compiled."""
    sys.path.insert(0, str(HERE.parents[2] / "tests" / "python"))
    read = importlib.import_module("as_python").as_python

    # Python has no `std.math`, and its own `math` gives the same.
    library = types.ModuleType("std.math")
    library.PI = math.pi
    for name in ("cos", "exp", "log", "sin", "sqrt"):
        setattr(library, name, getattr(math, name))
    sys.modules["std"] = types.ModuleType("std")
    sys.modules["std.math"] = library
    return read((HERE / "galaxy.crn").read_text(encoding="utf-8"))


def as_compiled() -> types.ModuleType:
    """The file as the extension module that it becomes."""
    carnelian.allow_imports()
    sys.path.insert(0, str(HERE))
    return importlib.import_module("galaxy")


def main() -> None:
    """Answers each request with the time that the step took, and the picture."""
    module = as_python() if sys.argv[1] == "python" else as_compiled()
    world = module.Galaxy(WIDTH, HEIGHT, STARS)
    while len(asked := sys.stdin.buffer.read(REQUEST.size)) == REQUEST.size:
        is_new, is_pulling, x, y, seconds = REQUEST.unpack(asked)
        if is_new:
            world = module.Galaxy(WIDTH, HEIGHT, STARS)

        begin = time.perf_counter()
        picture = world.step(is_pulling, x, y, seconds)
        took = time.perf_counter() - begin
        sys.stdout.buffer.write(ANSWER.pack(took) + picture)
        sys.stdout.buffer.flush()


if __name__ == "__main__":
    main()
