"""Measures `places.crn`, run by Python and as the extension module it becomes.

python tests/speed/places.py [PLACES]
"""

import platform
import random
import statistics
import sys
import time
from pathlib import Path
from types import ModuleType, SimpleNamespace

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests" / "python"))

from as_python import as_python  # noqa: E402
from crates import build_extension, to_rust  # noqa: E402

ROUNDS = 7


def places(module: ModuleType | SimpleNamespace, count: int) -> list[object]:
    """The same coordinates and names for both implementations."""
    made = random.Random(1)
    return [
        module.Place(f"shop {at}", made.uniform(0, 1000), made.uniform(0, 1000))
        for at in range(count)
    ]


def main():
    """Time one call per round and compare both names before reporting the medians."""
    count = int(sys.argv[1]) if len(sys.argv) > 1 else 3_000
    file = Path(__file__).with_name("places.crn")
    ours = build_extension("places", to_rust(file), is_fast=True)
    python = as_python(file.read_text(encoding="utf-8"))

    compiled: list[float] = []
    interpreted: list[float] = []
    inputs = [(ours, places(ours, count), compiled), (python, places(python, count), interpreted)]
    expected = ("shop 191", "shop 1465") if count == 3_000 else None
    for _ in range(ROUNDS):
        for module, points, samples in inputs:
            start = time.perf_counter_ns()
            pair = module.closest(points)
            samples.append((time.perf_counter_ns() - start) / 1_000_000)
            if expected is None:
                expected = pair
            if pair != expected:
                raise ValueError(f"closest returned {pair}, expected {expected}")
        inputs.reverse()

    print(f"{count:,} places, Python {platform.python_version()}, {platform.system()}")
    print(f"Closest: {expected}; median of {ROUNDS} calls")
    for label, times in [("Python", interpreted), ("Carnelian", compiled)]:
        samples = ", ".join(f"{ms:.3f}" for ms in times)
        print(f"{label:9} {statistics.median(times):9.3f} ms  [{samples}]")


if __name__ == "__main__":
    main()
