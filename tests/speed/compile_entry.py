"""Isolate the cost of a warm dispatch by putting the very same callable behind it."""

import statistics
import sys
import time
from concurrent.futures import Future

from carnelian.compiling import select


def empty() -> None:
    pass


def short(x: int) -> int:
    return x + 1


def sample(fn, args, count):
    start = time.perf_counter_ns()
    for _ in range(count):
        fn(*args)
    return (time.perf_counter_ns() - start) / count


def measure(fn, args, count):
    future = Future()
    future.set_result(fn)
    wrapped = select(fn, lambda request: future)
    assert wrapped(*args) == fn(*args)
    calls = [fn, wrapped]
    for call in calls:
        sample(call, args, count)
    pairs = []
    for i in range(24):
        row = [None, None]
        for j in (i % 2, 1 - i % 2):
            row[j] = sample(calls[j], args, count)
        pairs.append(row)
    info = wrapped.compile_info()
    assert info["native_calls"] == 25 * count and info["python_calls"] == 1
    direct, guarded = map(statistics.median, zip(*pairs, strict=True))
    extra = [b - a for a, b in pairs]
    delta = statistics.median(extra)
    mad = statistics.median(abs(x - delta) for x in extra)
    print(f"{fn.__name__}: {direct:.1f} -> {guarded:.1f} ns; extra {delta:.1f} ns (MAD {mad:.1f})")


if __name__ == "__main__":
    repeats = int(sys.argv[1]) if len(sys.argv) > 1 else 50000
    print(sys.version, repeats, "calls per sample, 24 alternating pairs")
    measure(empty, (), repeats)
    measure(short, (21,), repeats)
