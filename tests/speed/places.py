"""Measures `places.crn`, run by Python and as the extension module it becomes.

python tests/speed/places.py [PLACES]
"""

import platform
import random
import sys
import time
from collections.abc import Callable
from pathlib import Path
from types import ModuleType, SimpleNamespace

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests" / "python"))

from as_python import as_python  # noqa: E402
from crates import build_extension, to_rust  # noqa: E402

# Each way runs so often, and the best time counts.
TIMES = 5


def places(module: ModuleType | SimpleNamespace, count: int) -> list[object]:
    """So many places, which are the same every time."""
    made = random.Random(1)
    return [
        module.Place(f"shop {at}", made.uniform(0, 1000), made.uniform(0, 1000))
        for at in range(count)
    ]


def best(call: Callable[[], object]) -> float:
    """The shortest time that a call takes, in seconds."""
    times = []
    for _ in range(TIMES):
        begin = time.perf_counter()
        call()
        times.append(time.perf_counter() - begin)
    return min(times)


def main():
    count = int(sys.argv[1]) if len(sys.argv) > 1 else 3_000
    file = Path(__file__).with_name("places.crn")
    ours = build_extension("places", to_rust(file), is_fast=True)
    python = as_python(file.read_text(encoding="utf-8"))

    mine, theirs = places(ours, count), places(python, count)
    assert ours.closest(mine) == python.closest(theirs)
    slow = best(lambda: python.closest(theirs))
    fast = best(lambda: ours.closest(mine))
    print(f"{count:,} places, Python {platform.python_version()}, {platform.system()}")
    print(f"Python    {slow * 1000:8.1f} ms\nCarnelian {fast * 1000:8.1f} ms")
    print(f"{slow / fast:.0f} times as fast")


if __name__ == "__main__":
    main()
