"""Benchmark helpers agree with Python and preserve their caller's data."""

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
    values = [[4.0], [8.0, 2.0, 6.0, 4.0], [9.0, 1.0, 5.0, 3.0, 7.0], [0.0, 10.0, 20.0, 30.0, 40.0]]
    output = lines(folder, BENCH, values=values)
    for one, text in zip(values, output, strict=True):
        runs, minimum, median, mean, p95, maximum, stdev = text.split()
        ordered = sorted(one)
        scaled = 19 * (len(one) - 1)
        lower = scaled // 20
        upper = min(lower + 1, len(one) - 1)
        weight = (scaled % 20) / 20.0
        wanted = [
            len(one),
            ordered[0],
            (
                ordered[len(one) // 2]
                if len(one) % 2
                else ordered[len(one) // 2 - 1]
                + (ordered[len(one) // 2] - ordered[len(one) // 2 - 1]) / 2.0
            ),
            statistics.mean(one),
            ordered[lower] + (ordered[upper] - ordered[lower]) * weight,
            ordered[-1],
            0.0 if len(one) == 1 else statistics.stdev(one),
        ]
        assert int(runs) == wanted[0]
        assert [
            float(value) for value in [minimum, median, mean, p95, maximum, stdev]
        ] == pytest.approx(wanted[1:])


def test_measure_invokes_warmup_and_runs_exactly(folder: Path):
    program = folder / "markers.crn"
    program.write_text(
        """
from std.bench import measure


def work():
    print("work")


def main():
    stats = measure(3, 2, work)
    print(stats.runs)
""".lstrip(),
        encoding="utf-8",
    )
    code, said, why = run(program)
    assert code == 0, why
    assert said.splitlines() == ["work"] * 5 + ["3"]


def test_summarize_canonicalizes_zero_and_preserves_samples(folder: Path):
    program = folder / "zero.crn"
    program.write_text(
        """
from std.bench import summarize
from std.math import copysign


def main():
    samples = [-0.0, 2.5, 0.0]
    before = samples[:]
    stats = summarize(samples)
    print(samples == before, copysign(1.0, stats.min_ms), "-0.000" in str(stats))
""".lstrip(),
        encoding="utf-8",
    )
    code, said, why = run(program)
    assert code == 0, why
    assert said == "True 1.0 False\n"
