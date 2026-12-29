"""Numbers give what the modules of Python give."""

import decimal
import math
import statistics
from pathlib import Path

import pytest
from programs import lines

MATH = """
from std.math import ceil, floor, gcd, hypot, isclose, lcm, log2, log10, round_to, sqrt, trunc


def main():
    for value in VALUES:
        print(floor(value), ceil(value), trunc(value), sqrt(abs(value)))
        print(isclose(hypot(value, 3.0), sqrt(value * value + 9.0), rel_tol=1e-15))
        print([round_to(value, digits) for digits in range(-4, 6)])
        print([isclose(value, value + by) for by in [1e-12, 1e-9, 1e-6]])
    for value in WHOLE:
        print(gcd(value, 5040), lcm(value, 36), log2(float(abs(value))), log10(float(abs(value))))
"""


def test_numbers_are_as_in_python(folder: Path):
    values = [0.5, 1.5, 2.5, -0.5, -2.5, 0.0, 2.675, 1.005, 1e15, 99999.99999, 5.0, 50.0, 15.0]
    parts = [0.0, 0.125, 0.25, 0.345, 0.5, 0.675, 0.999]
    values += [sign * (n + part) for sign in [1, -1] for n in [0, 1, 7, 44, 8999] for part in parts]
    whole = [1, -8, 1000, 720720, 999999999, *range(2, 40)]

    wanted = []
    for one in values:
        parts = [math.floor(one), math.ceil(one), math.trunc(one)]
        wanted.append(" ".join(map(str, [*parts, math.sqrt(abs(one))])))
        wanted.append("True")
        wanted.append(str([round(one, digits) for digits in range(-4, 6)]))
        wanted.append(str([math.isclose(one, one + by) for by in [1e-12, 1e-9, 1e-6]]))
    for one in whole:
        parts = [math.gcd(one, 5040), math.lcm(one, 36), math.log2(abs(one)), math.log10(abs(one))]
        wanted.append(" ".join(map(str, parts)))
    assert lines(folder, MATH, values=values, whole=whole) == wanted


DECIMAL = """
from std.decimal import Decimal, parse_decimal


def main():
    for left, right in AMOUNTS:
        x = parse_decimal(left) or stop
        y = parse_decimal(right) or stop
        print(x, -x, abs(x), x == y, x < y, x <= y, x >= y)
        print(x + y, x - y, x * y, x / y)
        if x >= Decimal(0):
            print(x.sqrt())
    for text, style in ROUNDED:
        value = parse_decimal(text) or stop
        unit = parse_decimal("0.01") or stop
        print(value.quantize(unit, style), value.round_to(2), int(value), float(value))
"""


def test_decimal_keeps_the_digits_of_python(folder: Path):
    amounts = [
        ("1.10", "2.20"),
        ("1.0", "1.00"),
        ("-0.0000", "3.00"),
        ("0", "-1.000"),
        ("9999999999999999999999999999", "9876543210987654321098765432"),
        ("10000000000000000000000000005", "-0.0001"),
        ("1.23456789012345678901234567851", "1e-1000"),
        ("1e-1000", "1e+1000"),
        ("1.4e-7", "-6.25E+4"),
        ("0.000001", "3"),
        ("2.000", "7"),
        ("4.000", "0.0020"),
        ("-123.50", "-0.05"),
        ("1E+999998", "0.9"),
        ("1E-1000026", "1"),
        ("6E-1000026", "10"),
        ("-5E-1000026", "10"),
        ("1E-1000026", "0.6"),
        ("-0E+600000", "1E+600000"),
        ("0E-600000", "1E-600000"),
        ("0E+600000", "1E-600000"),
        ("0E-500000", "1E+600000"),
    ]
    rounded = [
        ("1234.565", decimal.ROUND_HALF_EVEN),
        ("-2.675", decimal.ROUND_HALF_DOWN),
        ("-2.665", decimal.ROUND_HALF_UP),
        ("0.000001", decimal.ROUND_UP),
        ("123.459", decimal.ROUND_DOWN),
        ("-0.001", decimal.ROUND_FLOOR),
        ("123.451", decimal.ROUND_CEILING),
        ("1.0501", decimal.ROUND_05UP),
        ("-9223372036854775808", decimal.ROUND_HALF_EVEN),
    ]
    wanted = []
    for left, right in amounts:
        x, y = decimal.Decimal(left), decimal.Decimal(right)
        wanted.append(f"{x} {-x} {abs(x)} {x == y} {x < y} {x <= y} {x >= y}")
        wanted.append(f"{x + y} {x - y} {x * y} {x / y}")
        if x >= 0:
            wanted.append(str(x.sqrt()))
    for text, style in rounded:
        value = decimal.Decimal(text)
        exact = value.quantize(decimal.Decimal("0.01"), rounding=style)
        wanted.append(f"{exact} {round(value, 2)} {int(value)} {float(value)}")
    assert lines(folder, DECIMAL, amounts=amounts, rounded=rounded) == wanted


STATISTICS = """
from std.statistics import correlation, linear_regression, mean, median, median_high, median_low
from std.statistics import mode, multimode, pstdev, pvariance, quantiles, stdev, variance


def main():
    for data in SAMPLES:
        print(mean(data), median(data), median_low(data), median_high(data))
        print(mode(data), multimode(data))
        print(variance(data), pvariance(data), stdev(data), pstdev(data))
        print(quantiles(data), quantiles(data, n=5, method="inclusive"))
    for x, y in PAIRS:
        print(correlation(x, y), linear_regression(x, y))
"""


def test_inclusive_percentiles(folder: Path):
    """Compare each integer percentile with the inclusive cuts of Python."""
    program = """
from std.statistics import percentile


def main():
    for values in SAMPLES:
        for percent in range(101):
            print(percentile(values, percent))
"""
    samples = [[3.0, -1.0], [7.0, 0.0, 2.0, 10.0, 4.0], [-1.0, -1.0, -3.0]]
    expected = []
    for values in samples:
        expected.append(min(values))
        expected.extend(statistics.quantiles(values, n=100, method="inclusive"))
        expected.append(max(values))
    actual = [float(line) for line in lines(folder, program, samples=samples)]
    assert actual == pytest.approx(expected)


def test_statistics_round_as_in_python(folder: Path):
    s = statistics
    samples = [
        [1e16, 1.0, -1e16],
        [1e16, 1e16 + 2.0],
        [0.1, 0.3, 0.2, 0.1, 0.2],
        [1.0, 1.0000000000000002],
        [3.0, 3.0],
        [5e-324, 0.0, 5e-324],
        [1e-150, -1e-150, 2e-150],
        [1.5, 2.5, -9.25, 4.0],
    ]
    pairs = [
        (samples[0], [0.0, 1.0, 2.0]),
        (samples[-1], [1.1, 3.4, 2.8, 5.6]),
        ([1.0, 2.0, 3.0], [6.0, 4.0, 2.0]),
    ]
    wanted = []
    for data in samples:
        wanted.append(f"{s.mean(data)} {s.median(data)} {s.median_low(data)} {s.median_high(data)}")
        wanted.append(f"{s.mode(data)} {s.multimode(data)}")
        spread = [s.variance(data), s.pvariance(data), s.stdev(data), s.pstdev(data)]
        wanted.append(" ".join(map(str, spread)))
        wanted.append(f"{s.quantiles(data)} {s.quantiles(data, n=5, method='inclusive')}")
    for x, y in pairs:
        wanted.append(f"{s.correlation(x, y)} {tuple(s.linear_regression(x, y))}")
    assert lines(folder, STATISTICS, samples=samples, pairs=pairs) == wanted
