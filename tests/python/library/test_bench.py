"""Benchmark summaries agree with Python, and timing calls the supplied work."""

import statistics
from pathlib import Path

import pytest
from programs import lines, run

BENCH = """
from std.bench import summarize


def main():
    for values in VALUES:
        stats = summarize(values)
        print(
            stats.runs, stats.min_ms, stats.median_ms, stats.mean_ms,
            stats.p95_ms, stats.max_ms, stats.stdev_ms
        )
"""


def test_bench_summary_matches_statistics(folder: Path):
    """Check summary fields against the standard library's inclusive percentiles."""
    values = [[4.0], [8.0, 2.0, 6.0, 4.0], [9.0, 1.0, 5.0, 3.0, 7.0], [0.0, 10.0, 20.0, 30.0, 40.0]]
    output = lines(folder, BENCH, values=values)
    for samples, text in zip(values, output, strict=True):
        p95 = samples[0]
        if len(samples) > 1:
            p95 = statistics.quantiles(samples, n=20, method="inclusive")[-1]
        expected = [
            len(samples),
            min(samples),
            statistics.median(samples),
            statistics.mean(samples),
            p95,
            max(samples),
            statistics.stdev(samples) if len(samples) > 1 else 0.0,
        ]
        assert [float(field) for field in text.split()] == pytest.approx(expected)


def test_measure_invokes_warmup_and_runs_exactly(folder: Path):
    """Only measured runs count, even when warmup is omitted or zero."""
    program = """
from std.bench import measure


def work() -> int:
    print("work")
    return 1


def main():
    print(measure(3, work, warmup=2).runs)
    print(measure(2, work).runs)
    print(measure(1, work, warmup=0).runs)
"""
    assert lines(folder, program) == ["work"] * 5 + ["3"] + ["work"] * 3 + ["2", "work", "1"]

    empty = program.replace("work() -> int", "work()").replace("    return 1", "")
    path = folder / "empty.crn"
    path.write_text(empty, encoding="utf-8")
    code, _, reason = run(path)
    assert code == 1 and "`work` is () -> T" in reason


def test_summarize_canonicalizes_zero_and_preserves_samples(folder: Path):
    """The minimum is positive zero and the input retains its sign and order."""
    program = """
from std.bench import summarize
from std.math import copysign


def main():
    samples = [2.5, -0.0, 0.0]
    stats = summarize(samples)
    print(samples, copysign(1.0, stats.min_ms), "-0.000" in str(stats))
"""
    assert lines(folder, program) == ["[2.5, -0.0, 0.0] 1.0 False"]
