"""What has no answer stops the program, and says why."""

import os
import re
import subprocess
from pathlib import Path

from programs import run

HASH_STOPS = {
    'blake2b(b"", -1).digest_size': "digest size",
    'blake2b(b"", 0).digest_size': "digest size",
    'blake2b(b"", 65).digest_size': "digest size",
    'blake2s(b"", 33).digest_size': "digest size",
    "blake3(length=-1).digest_size": "non-negative",
    "shake_128().hexdigest(-1)": "non-negative",
    "shake_128().hexdigest(9223372036854775807)": "output is too large",
    "blake3(length=9223372036854775807).hexdigest()": "output is too large",
    'Shake("sha256").name': "choose from shake_128, shake_256",
    'Hash("sha256", digest_size=16).name': "fixed digest size",
    'hmac(b"", b"", "shake_256").name': "choose from md5, sha1, sha224, sha256",
    '(file_digest("", "bad") or stop).name': "blake2b, blake2s, blake3",
}

STOPS = {
    "sqrt(-1.0)": "there is no result for -1.0",
    "log(0.0)": "too large",
    "exp(1000.0)": "too large",
    "float(floor(nan))": "",
    "float(trunc_div(1, 0))": "division by zero",
    "float(trunc_div(-9223372036854775808, -1))": "",
    "float(factorial(-1))": "no factorial",
    "float(factorial(21))": "",
    "seconds(-1).total_seconds()": "never negative",
    "(seconds(1) - seconds(2)).total_seconds()": "never negative",
    "float(len(chunked([1], 0)))": "at least one item",
    "float(choice(nothing))": "nothing to choose from",
    "float(len(sample([1], 2)))": "at most all",
    "float(randint(2, 1))": "no number from low to high",
    "float(len(stringify(Json.Float(nan))))": "no way to write",
    'float(len(write_dicts(["a"], [{"b": "1"}])))': "no column `b`",
    'float(len("a".center(5, "")))': "one character",
    'float(len((Parser("p").parse([]) or stop).option("no") or ""))': "no option `no`",
    'Decimal("2.x")': "expected a decimal digit",
    "Decimal(1) / Decimal(0)": "decimal division by zero",
    "Decimal(-1).sqrt()": "no square root",
    'parse_decimal("1e1000000") or stop': "decimal exponent out of range",
    'parse_decimal("1e-1000027") or stop': "decimal exponent out of range",
    '(parse_decimal("1e999999") or stop) * Decimal(10)': "decimal exponent out of range",
    'Decimal(1).quantize(Decimal(0), "bad")': "unknown decimal rounding",
    "Decimal(1).round_to(28)": "too many digits for quantize",
    "mean([])": "at least one value",
    "median([])": "at least one value",
    "median_low(nothing)": "at least one value",
    "median_high(nothing)": "at least one value",
    "mode(nothing)": "at least one value",
    "variance([1.0])": "not enough values",
    "pvariance([])": "not enough values",
    "stdev([0.0])": "not enough values",
    "pstdev([])": "not enough values",
    "percentile([], 50)": "at least one value",
    "percentile([1.0], -1)": "between 0 and 100",
    "percentile([1.0], 101)": "between 0 and 100",
    "percentile([1.0, nan], 0)": "finite observations",
    "percentile([inf], 100)": "finite observations",
    "quantiles([], n=3)": "at least one value",
    "quantiles([1.0], n=0)": "at least one interval",
    "correlation([1.0], [2.0])": "at least two pairs",
    "correlation([1.0, 2.0], [1.0, 1.0])": "two lists that vary",
    "linear_regression([1.0, 2.0], [2.0])": "same length",
    "linear_regression([1.0, 1.0], [1.0, 2.0])": "nonzero sum of squares",
    "linear_regression([1e-170, -1e-170], [1.0, 2.0])": "nonzero sum of squares",
    "float(Date(2023, 2, 29).day)": "day 29 is out of range",
    "float(Date(2024, 13, 1).month)": "month 13 is out of range",
    "float(Date(0, 1, 1).year)": "year 0 is out of range",
    "float(DateTime(2024, 1, 1, 24, 0, 0).hour)": "hour 24 is out of range",
    "float(DateTime(2024, 1, 1, 0, 0, 0, 0, 1440).hour)": "offset 1440 is out of range",
    "float(1 if DateTime(2024, 1, 1) < DateTime(2024, 1, 1, offset_minutes=0) else 0)": (
        "cannot compare"
    ),
    "float(1 if DateTime(2024, 1, 1) <= DateTime(2024, 1, 1, offset_minutes=0) else 0)": (
        "cannot compare"
    ),
    "(DateTime(2024, 1, 1) - DateTime(2024, 1, 1, offset_minutes=0)).total_seconds()": (
        "cannot subtract"
    ),
    "float(DateTime(2024, 1, 1).to_offset(0).hour)": "cannot convert",
    "DateTime(2024, 1, 1).timestamp()": "no Unix timestamp",
    'float(len(Date(2024, 1, 1).strftime("%q")))': "unknown format directive",
    "float((Date(9999, 12, 31) + TimeDelta(days=1)).year)": "out of range",
    "float((run(no_args) or stop).code)": "args must not be empty",
    'float((run(["cargo"], timeout=-1.0) or stop).code)': "non-negative finite",
    'float((run(["cargo"], timeout=nan) or stop).code)': "non-negative finite",
    'float((run(["cargo"], env={"A=B": "1"}) or stop).code)': "must not contain `=`",
    'float((run(["cargo"], env={"": "1"}) or stop).code)': "must not be empty",
    'Uuid("short")': "UUID must have 32 hex digits",
    'float(len(Uuid(b"short").as_bytes()))': "a UUID has 16 bytes",
    "float(len(token_bytes(-1) or stop))": "never negative",
    "float(randbelow(0) or stop)": "upper bound must be positive",
    "float(randbelow(-5) or stop)": "upper bound must be positive",
    "float(secret_choice(nothing) or stop)": "nothing to choose from",
    **HASH_STOPS,
    "summarize([])": "at least one sample",
    "summarize([-1.0])": "finite and non-negative",
    "summarize([nan])": "finite and non-negative",
    "measure(0, work)": "runs must be above 0",
    "speedup(0.0, 1.0)": "times must be above 0",
    "speedup(1.0, -1.0)": "times must be above 0",
    "float(len(ByteBuffer(ByteOrder.Big, capacity=-1)))": "a capacity is never negative",
    "reader.read_int(9) or stop": "an integer takes 1 to 8 bytes",
    "reader.read_float(3) or stop": "a float takes 4 or 8 bytes",
    "len(reader.read_bytes(-1) or stop)": "a byte count is never negative",
    'float(len(unified_diff("a", "b", context=-1)))': "context must not be negative",
    r'unified_diff("a", "b", to_label="two\nlines")': "a diff label must fit on one line",
    'with_name("a/b", ".")': "a name has no separators",
    'with_name("a/b", "c/d")': "a name has no separators",
    'with_suffix("a.txt", "txt")': "a suffix starts with a dot",
    'rgb("x", -1, 0, 0)': "an RGB component is from 0 to 255",
    "_bad_move()": "terminal positions are from 1 to 65535",
    "_bad_poll()": "a timeout is never negative",
}


STOPPING = """
from std.bytes import ByteBuffer, ByteOrder, ByteReader
from std.cli import Parser
from std.csv import write_dicts
from std.datetime import Date, DateTime, TimeDelta
from std.decimal import Decimal, parse_decimal
from std.diff import unified_diff
from std.env import program, variable_or
from std.hashlib import Hash, Shake, blake2b, blake2s, blake3, file_digest, hmac, shake_128
from std.json import Json, stringify
from std.math import exp, factorial, floor, inf, log, nan, sqrt, trunc_div
from std.path import with_name, with_suffix
from std.process import run
from std.random import choice, randint, sample
from std.secrets import choice as secret_choice, randbelow, token_bytes
from std.seq import chunked
from std.bench import measure, speedup, summarize
from std.statistics import correlation, linear_regression, mean, median, median_high, median_low
from std.statistics import mode, percentile, pstdev, pvariance, quantiles, stdev, variance
from std.term import move_to, poll_key, rgb
from std.time import seconds
from std.uuid import Uuid


def work() -> int:
    return 1


def _bad_move() -> str:
    try:
        move_to(0, 1)
    except IoError:
        return ""
    return ""


def _bad_poll() -> str:
    try:
        poll_key(-1)
    except IoError:
        return ""
    return ""


def main():
    reader = ByteReader(b"", ByteOrder.Big)
    nothing: list[int] = []
    no_args: list[str] = []
    match int(variable_or("CASE", "")) or stop:
CASES
        case _:
            print(program())
            print("begin")
"""


def test_json_stops_on_cycles_but_not_repeated_values(folder: Path):
    """The same list can appear twice, but not inside itself."""
    program = folder / "circular.crn"
    program.write_text(
        """from std.json import Json, stringify


def main():
    items: list[Json] = []
    value = Json.List(items)
    print(stringify(Json.List([value, value])))
    items.append(value)
    print(stringify(value))
""",
        encoding="utf-8",
    )
    code, said, why = run(program)
    assert code != 0 and said == "[[],[]]\n", why
    assert "JSON cannot contain a value inside itself" in why, why


def test_json_record_cycle(folder: Path):
    """A record may be reused in a list, but its next field cannot refer back to it."""
    program = folder / "links.crn"
    program.write_text(
        """from std.json import parse_json, to_json


class Link:
    next: Link | None = None


def main():
    link = parse_json[Link]("{}") or stop
    print(to_json([link, link]))
    link.next = link
    print(to_json(link))
""",
        encoding="utf-8",
    )
    code, said, why = run(program)
    assert code != 0 and said == '[{"next":null},{"next":null}]\n', why
    assert "JSON cannot contain a value inside itself" in why, why


def test_what_has_no_answer_stops_the_program(folder: Path):
    cases = [f"        case {at}:\n            print({call})" for at, call in enumerate(STOPS)]
    program = folder / "stopping.crn"
    text = STOPPING.replace("CASES", "\n".join(cases))
    program.write_text(text.lstrip(), encoding="utf-8")

    # The control run reports the executable that carries the source map for all cases.
    code, said, why = run(program, CASE=str(len(cases)))
    binary, _, output = said.partition("\n")
    assert (code, output) == (0, "begin\n"), why
    for at, (call, message) in enumerate(STOPS.items()):
        ran = subprocess.run(
            [binary],
            input="",
            env={**os.environ, "CASE": str(at)},
            capture_output=True,
            encoding="utf-8",
        )
        assert ran.returncode != 0 and ran.stdout == "", call
        why = ran.stderr
        assert message in why and "panicked" not in why, f"{call}: {why}"
        if call in HASH_STOPS:
            trace = r"Traceback .*\n  \S+/stopping\.crn:\d+, in main\nstd/hashlib\.crn:\d+: .+\n"
            assert re.fullmatch(trace, why), f"{call}: {why}"
