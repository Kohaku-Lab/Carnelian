"""The standard library: its own tests, the results of the modules of Python, and what stops."""

import base64
import collections
import csv
import decimal
import datetime
import hashlib
import hmac
import io
import itertools
import json
import logging
import math
import os
import re
import statistics
import secrets
import subprocess
import sys
import tempfile
import textwrap
import urllib.parse
import uuid
import zlib
from collections.abc import Iterator
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
LIBRARY = ROOT / "src" / "carnelian-rust" / "stdlib"
TESTS = LIBRARY / "tests"


def run(program: Path, *args: str, given: bytes = b"", **variables: str) -> tuple[int, str, str]:
    """Runs a program with this input. Gives its code and texts."""
    command = [sys.executable, "-m", "carnelian", "run", str(program), *args]
    environment = {**os.environ, **variables}
    ran = subprocess.run(command, input=given, env=environment, capture_output=True, check=False)
    said, why = (text.decode().replace("\r\n", "\n") for text in (ran.stdout, ran.stderr))
    return ran.returncode, said, why


@pytest.fixture
def folder() -> Iterator[Path]:
    """An empty folder that is gone after the test."""
    with tempfile.TemporaryDirectory() as made:
        yield Path(made)


@pytest.mark.parametrize("program", sorted(TESTS.glob("*.crn")), ids=lambda one: one.stem)
def test_a_module_passes_its_own_tests(program: Path):
    code, _, why = run(
        program,
        given=b"Ann\r\n\r\nx\r\ny\rz",
        CARNELIAN_HAS_INPUT="yes",
        CARNELIAN_PYTHON=sys.executable,
    )
    assert code == 0, why


def test_the_document_tells_of_every_name():
    text = (ROOT / "docs" / "library" / "README.md").read_text(encoding="utf-8")
    parts = dict(re.findall(r"^### `(std\.\w+)`\n(.*?)(?=^##|\Z)", text, re.MULTILINE | re.DOTALL))
    modules = [file for file in LIBRARY.rglob("*.crn") if TESTS not in file.parents]
    assert len(modules) == 23

    for file in modules:
        source = file.read_text(encoding="utf-8")
        names = re.findall(r"^(?:def|class|enum) ([A-Za-z]\w*)", source, re.MULTILINE)
        names += re.findall(r"^([A-Z]\w*) = ", source, re.MULTILINE)
        part = parts.pop(f"std.{file.stem}", None) or parts[f"std.{file.parent.name}"]
        missing = [name for name in names if not re.search(rf"`[^`\n]*\b{name}\b[^`\n]*`", part)]
        assert names and not missing, f"{file.stem}: {missing}"
    assert list(parts) == ["std.encoding"]


def test_levels_match_python_logging(folder: Path):
    output = io.StringIO()
    handler = logging.StreamHandler(output)
    handler.setFormatter(logging.Formatter("%(levelname)s %(name)s: %(message)s"))
    levels = [logging.DEBUG, logging.INFO, logging.WARNING, logging.ERROR, 100]
    for threshold in [logging.WARNING, *levels]:
        root = logging.Logger("root", level=threshold)
        shop = logging.Logger("shop")
        stock = logging.Logger("shop.stock")
        shop.parent = stock.parent = root
        root.addHandler(handler)
        root.debug("checking")
        shop.info("started")
        root.warning("sold out")
        stock.error("missing Ω")

    code, said, why = run(TESTS / "test_logging.crn")
    assert code == 0 and not said, why
    timestamp = r"^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}\.\d{3}Z "
    assert all(re.match(timestamp, line) for line in why.splitlines())
    assert re.sub(timestamp, "", why, flags=re.MULTILINE) == output.getvalue()

    program = folder / "bad.crn"
    source = "from std.logging import set_level\n\ndef main():\n    set_level(12)\n"
    program.write_text(source, encoding="utf-8")
    code, _, why = run(program)
    assert code != 0 and "expected DEBUG" in why, why


def test_a_program_gets_what_stands_behind_it(folder: Path):
    program = folder / "said.crn"
    text = "from std.env import args\n\n\ndef main():\n    print(args())\n"
    program.write_text(text, encoding="utf-8")
    assert run(program, "-x", "a b", "--help")[:2] == (0, "['-x', 'a b', '--help']\n")
    assert run(program)[:2] == (0, "[]\n")


def literal(value: object) -> str:
    """A value as a program writes it."""
    match value:
        case str():
            special = {"\\": "\\\\", '"': '\\"'}
            letters = (
                f"\\u{ord(one):04x}" if ord(one) < 32 else special.get(one, one) for one in value
            )
            return f'"{"".join(letters)}"'
        case bytes():
            return 'b"' + "".join(f"\\x{byte:02x}" for byte in value) + '"'
        case list():
            return f"[{', '.join(literal(one) for one in value)}]"
        case tuple():
            return f"({', '.join(literal(one) for one in value)})"
        case _:
            return repr(value)


def lines(folder: Path, head: str, **values: object) -> list[str]:
    """What a program prints, where each `NAME` stands for one of the values."""
    for name, value in values.items():
        head = head.replace(name.upper(), literal(value))
    program = folder / "program.crn"
    program.write_text(head.lstrip(), encoding="utf-8")

    code, said, why = run(program)
    assert code == 0, why
    return said.split("\n")[:-1]


JSON = """
from std.json import JsonError, parse, stringify


def main():
    for text in TEXTS:
        try:
            value = parse(text)
            print(stringify(value))
            print("|".join(stringify(value, indent=2).split("\\n")))
        except JsonError:
            print("wrong")
"""


def test_json_is_read_and_written_as_in_python(folder: Path):
    texts = [
        *["0", "-0", "-0.0", "1.0", "1e5", "1E-7", "12345678901234567890.5", "9007199254740993"],
        *["1e16", "1e15", "0.1", "5e-324", "123456789012345680.0", "true", "null", '"a"', '""'],
        *['"\\u00e9\\ud83d\\ude00\\n\\/\\b\\f"', '"\\u0000\\u001f\\u007f"', '"\u2028 é"'],
        *[
            "[]",
            "{}",
            "[[], {}, [1, [2]]]",
            '{"b": 1, "a": [1.5], "b": {"c": null}}',
            " [ 1 , 2 ] ",
        ],
        *["", "01", "1.", ".5", "+1", "1e", "[1,]", "[1 2]", '{"a"}', '{"a":1,}', "{a:1}", "'a'"],
        *[
            '"\t"',
            '"\\x"',
            '"\\u12g4"',
            '"a',
            "nul",
            "True",
            "[1]]",
            "[",
            '{"a":',
            "--1",
            "\ufeff1",
        ],
    ]

    wanted = []
    for text in texts:
        try:
            value = json.loads(text)
        except json.JSONDecodeError:
            wanted.append("wrong")
            continue
        wanted.append(json.dumps(value, separators=(",", ":"), ensure_ascii=False))
        wanted.append(json.dumps(value, indent=2, ensure_ascii=False).replace("\n", "|"))
    assert lines(folder, JSON, texts=texts) == wanted


CSV = """
from std.csv import CsvError, parse_rows, write_rows


def main():
    for text in TEXTS:
        try:
            print(parse_rows(text))
        except CsvError:
            print("wrong")
    for rows in ROWS:
        print(list([ord for ord in write_rows(rows).encode()]))
"""


def test_csv_is_read_and_written_as_in_python(folder: Path):
    texts = [
        *["a,b\nc,d", "a,b\r\nc,d\r\n", "a\n\nb\n", "\n", ",", ",\n", '"a,b","c""d"', '"a\r\nb",c'],
        *['""', '"",', 'a,"', '"a"b', '"a" ,b', " a , b ", 'é,"ü"', "\n\n", '""\n"x"'],
    ]
    rows = [
        [["a", "b"], ["c"]],
        [["a,b", 'c"d', "e\nf", "g\rh"], ["", ""], [""]],
        [[" a", "é"], ["'"]],
    ]

    wanted = []
    for text in texts:
        try:
            wanted.append(str(list(csv.reader(io.StringIO(text, newline=""), strict=True))))
        except csv.Error:
            wanted.append("wrong")
    for one in rows:
        out = io.StringIO(newline="")
        csv.writer(out).writerows(one)
        wanted.append(str(list(out.getvalue().encode())))
    assert lines(folder, CSV, texts=texts, rows=rows) == wanted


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
        print(x, -x, x.abs(), x == y, x < y)
        print(x + y, x - y, x * y, x / y)
        if not x < Decimal(0):
            print(x.sqrt())
    for text, style in ROUNDED:
        value = parse_decimal(text) or stop
        unit = parse_decimal("0.01") or stop
        print(value.quantize(unit, style), value.round_to(2), value.as_int(), value.as_float())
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
        wanted.append(f"{x} {-x} {abs(x)} {x == y} {x < y}")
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


ENCODING = """
from std.encoding.base64 import decode, encode, encode_url
from std.encoding.url import encode_query, parse_query, percent_encode


def main():
    for data in DATA:
        print(encode(data), encode_url(data), (decode(encode(data)) or stop) == data)
    for text in TEXTS:
        print(percent_encode(text))
    print(encode_query(PAIRS))
    for query in QUERIES:
        print(parse_query(query) or stop)
"""


def test_bytes_and_urls_are_written_as_in_python(folder: Path):
    data = [bytes(range(250, 250 - size, -1)) for size in range(8)] + [bytes(range(256))]
    texts = ["a b/c?d=é&~-._", "100%", "", "日本"]
    pairs = [("a b", "c&d"), ("é", "=")]
    queries = ["a=1&b=2", "a+b=c%20d&&x", "a=b=c&d=", "%C3%A9=%2B"]

    wanted = []
    for one in data:
        texts_of = [base64.b64encode(one).decode(), base64.urlsafe_b64encode(one).decode()]
        wanted.append(" ".join([*texts_of, "True"]))
    wanted += [urllib.parse.quote(one, safe="") for one in texts]
    wanted.append(urllib.parse.urlencode(pairs, quote_via=urllib.parse.quote, safe=""))
    wanted += [str(urllib.parse.parse_qsl(one, keep_blank_values=True)) for one in queries]
    assert lines(folder, ENCODING, data=data, texts=texts, pairs=pairs, queries=queries) == wanted


TEXT = """
from std.text import center, count, dedent, indent, last_position, pad_left, pad_right, position
from std.text import trim_end, trim_start, wrap_words


def main():
    for text in TEXTS:
        print([dedent(text), indent(text, "> "), trim_start(text), trim_end(text)])
        print([center(text, width, "*") for width in range(12)])
        print([pad_left(text, 7), pad_right(text, 7)])
        for needle in ["a", "ab", " ", "é"]:
            first, last = position(text, needle), last_position(text, needle)
            print(-1 if first is None else first, -1 if last is None else last, count(text, needle))
    print([wrap_words(WORDS, width) for width in range(9, 30)])
"""


def test_text_is_changed_as_in_python(folder: Path):
    texts = [
        "ab",
        "abab a",
        "  a\n    b\n\n  c\n",
        "\ta\n\t  b\n   \n",
        " é a é ",
        "",
        "a\n b",
        "x",
    ]
    words = "The quick brown fox jumps over the lazy dog, and then it rests for a while."

    wanted = []
    for one in texts:
        parts = [textwrap.dedent(one), textwrap.indent(one, "> "), one.lstrip(), one.rstrip()]
        wanted.append(str(parts))
        wanted.append(str([one.center(width, "*") for width in range(12)]))
        wanted.append(str([one.rjust(7), one.ljust(7)]))
        for needle in ["a", "ab", " ", "é"]:
            wanted.append(f"{one.find(needle)} {one.rfind(needle)} {one.count(needle)}")
    wanted.append(str([textwrap.wrap(words, width) for width in range(9, 30)]))
    assert lines(folder, TEXT, texts=texts, words=words) == wanted


COLLECTIONS = """
from std.collections import Counter, Deque, Heap


def main():
    queue = Deque[int]()
    heap = Heap[int]()
    for step, value in STEPS:
        match step:
            case 0:
                queue.push_back(value)
            case 1:
                queue.push_front(value)
            case 2:
                print(queue.pop_back(), queue.front(), queue.back())
            case _:
                print(queue.pop_front(), queue.get(1), queue.get(-2))

        if step < 2:
            heap.push(value)
        else:
            print(heap.pop(), heap.peek(), len(heap))
    print(queue.to_list(), len(queue), heap.pop_all())

    counts = Counter([value for step, value in STEPS])
    counts.subtract(Counter([1, 1, 2, 99]))
    print(counts.most_common(), counts.most_common(3), counts.total(), counts[12345])
"""


def test_collections_give_what_those_of_python_give(folder: Path):
    # Every four things to do, one after the other: some fill the queue, and some empty it.
    every = [step for steps in itertools.product(range(4), repeat=4) for step in steps]
    steps = [(step, at * 5 % 12) for at, step in enumerate(every)]

    wanted, queue, heap = [], collections.deque(), []
    for step, value in steps:
        if step < 2:
            (queue.append if step == 0 else queue.appendleft)(value)
            heap = sorted([*heap, value])
            continue

        taken = (queue.pop if step == 2 else queue.popleft)() if queue else None
        ends = [queue[0], queue[-1]] if queue else [None, None]
        near = [queue[1], queue[-2]] if len(queue) > 1 else [None, None]
        wanted.append(" ".join(map(str, [taken, *(ends if step == 2 else near)])))
        least = heap.pop(0) if heap else None
        wanted.append(f"{least} {heap[0] if heap else None} {len(heap)}")
    wanted.append(f"{list(queue)} {len(queue)} {heap}")

    counts = collections.Counter(value for _, value in steps)
    counts.subtract(collections.Counter([1, 1, 2, 99]))
    wanted.append(f"{counts.most_common()} {counts.most_common(3)} {counts.total()} 0")
    assert lines(folder, COLLECTIONS, steps=steps) == wanted


DATETIME = """
from std.datetime import (
    Date,
    DateTime,
    DateTimeError,
    TimeDelta,
    from_timestamp,
    parse_date,
    parse_datetime,
    strptime,
SECRETS = """
from std.secrets import compare_digest, token_bytes, token_hex, token_urlsafe


def main():
    for size in SIZES:
        print(
            len(token_bytes(size) or stop),
            len(token_hex(size) or stop),
            len(token_urlsafe(size) or stop),
        )
    for left, right in PAIRS:
        print(compare_digest(left, right))
"""


def test_secrets_matches_python(folder: Path):
    sizes = [0, 1, 2, 3, 4, 15, 16, 32, 64]
    pairs = [
        (b"", b""),
        (b"abc", b"abc"),
        (b"abc", b"abd"),
        (b"abc", b"ab"),
        (b"\x00\xff", b"\x00\xff"),
        (b"\x00\xff", b"\x00\xfe"),
    ]
    wanted = [
        f"{len(secrets.token_bytes(s))} {len(secrets.token_hex(s))} {len(secrets.token_urlsafe(s))}"
        for s in sizes
    ]
    wanted += [str(secrets.compare_digest(left, right)) for left, right in pairs]
    assert lines(folder, SECRETS, sizes=sizes, pairs=pairs) == wanted


UUID = """
from std.uuid import (
    UuidError,
    namespace_dns,
    namespace_oid,
    namespace_url,
    namespace_x500,
    parse_uuid,
    uuid5,
)


def main():
    fmt = "%Y-%m-%d %H:%M:%S %f %z %j %y %a %A %b %B %p %I %%"
    fmt_early = "%Y-%m-%d %H:%M:%S %f %z %j %a %A %b %B %p %I %%"
    for y, m, d in DAYS:
        day = Date(y, m, d)
        iso_y, iso_w, iso_wd = day.iso_calendar()
        shifted = day + TimeDelta(days=10, hours=5)
        back = day.earlier(TimeDelta(hours=1))
        print(
            day.isoformat(),
            day.weekday(),
            day.isoweekday(),
            iso_y,
            iso_w,
            iso_wd,
            day.day_of_year(),
            day.to_ordinal(),
            shifted.isoformat(),
            back.isoformat(),
            (shifted - day).days,
            day.strftime(fmt if y >= 1900 else fmt_early),
        )

    for days, secs, us in DELTAS:
        td = TimeDelta(days, secs, us)
        print(
            td.days,
            td.seconds,
            td.microseconds,
            str(td),
            td.total_seconds(),
            str(-td),
            str(td * 3),
            str(td * -2),
        )

    for y, m, d, hh, mm, ss, us, off in MOMENTS:
        offset: int | None = None if off == 9999 else off
        dt = DateTime(y, m, d, hh, mm, ss, us, offset)
        extra = ""
        if offset is not None:
            conv = dt.to_offset(-330)
            back = from_timestamp(dt.timestamp(), offset)
            extra = f"{conv.isoformat()}|{dt.timestamp()}|{back == dt}"
        print(
            dt.isoformat(),
            str(dt),
            (dt + TimeDelta(hours=25, microseconds=7)).isoformat(),
            dt.earlier(TimeDelta(minutes=90)).isoformat(),
            dt.strftime(fmt),
            extra,
        )

    for text in RAW_DATES:
        try:
            print((parse_date(text) or raise).isoformat())
        except DateTimeError:
            print("wrong")

    for text in RAW_DATETIMES:
        try:
            print((parse_datetime(text) or raise).isoformat())
        except DateTimeError:
            print("wrong")

    for text, pattern in FORMATS:
        try:
            print((strptime(text, pattern) or raise).isoformat())
        except DateTimeError:
    namespaces = [namespace_dns(), namespace_url(), namespace_oid(), namespace_x500()]
    for ns in namespaces:
        for name in NAMES:
            u = uuid5(ns, name)
            print(str(u), u.hex(), u.version())
    for text in TEXTS:
        try:
            u = parse_uuid(text)
            print(str(u), u.version())
        except UuidError:
            print("wrong")
"""


def test_dates_and_times_match_python(folder: Path):
    dates = [
        (1, 1, 1),
        (5, 3, 4),
        (1900, 2, 28),
        (1970, 1, 1),
        (2000, 2, 29),
        (2019, 12, 30),
        (2020, 12, 31),
        (2021, 1, 1),
        (2021, 1, 4),
        (2023, 3, 1),
        (2024, 2, 29),
        (2024, 12, 31),
        (9999, 12, 20),
    ]
    deltas = [
        (0, 0, 0),
        (1, 0, 0),
        (-1, 0, 0),
        (2, 3661, 5),
        (-2, 0, 0),
        (0, -1, 0),
        (0, 0, -1),
        (-1, 86399, 999999),
        (10, 43200, 123456),
    ]
    datetimes = [
        (2024, 1, 2, 0, 5, 9, 42, 9999),
        (2024, 1, 2, 12, 0, 0, 0, 9999),
        (2024, 1, 2, 13, 30, 45, 500000, 0),
        (2023, 12, 31, 23, 30, 0, 0, 480),
        (1969, 12, 31, 23, 59, 59, 500000, 0),
        (2024, 6, 15, 8, 15, 30, 1, -330),
        (1970, 1, 1, 0, 0, 0, 0, 0),
    ]
    iso_dates = [
        "2024-02-29",
        "20240229",
        "2024-W01-1",
        "2024W011",
        "2019-W01",
        "2020W53",
        "2020-W53-7",
        "0001-01-01",
        "9999-12-31",
        "2024-02-30",
        "2023-02-29",
        "2024-W53-1",
        "2024-W01-0",
        "2024-2-9",
        "2024-w01-1",
        "2024W01-1",
        "2024-001",
        "",
    ]
    iso_datetimes = [
        "2024-01-02",
        "20240102",
        "2024-W01-2",
        "2024W012",
        "2024-W01T16:20",
        "2024W01T16",
        "2024-01-02T03",
        "2024-01-02T03:04",
        "2024-01-02 03:04:05",
        "2024-01-02_03:04:05",
        "2024-01-02T030405",
        "2024-01-02T03:04:05.1",
        "2024-01-02T03:04:05.123456789",
        "2024-01-02T03:04:05,5",
        "2024-01-02T03:04:05Z",
        "2024-01-02T03:04:05+08",
        "2024-01-02T03:04:05+08:30",
        "2024-01-02T03:04:05+0830",
        "2024-01-02T03:04:05-05:00",
        "2024-01-02T03:04:05-00:00",
        "2024-01-02T03:04:05+08:30:00",
        "2024-01-02T03:04:05z",
        "2024-01-02T24:00:00",
        "2024-01-02T03:04:05+24:00",
        "2024-01-02T03:04:05.",
        "2024-01-02T0304:05",
        "2024-01-02Z",
    ]
    strptime_cases = [
        ("2024-01-02", "%Y-%m-%d"),
        ("2024-1-2", "%Y-%m-%d"),
        ("68-01-01", "%y-%m-%d"),
        ("69-01-01", "%y-%m-%d"),
        ("2024 060", "%Y %j"),
        ("2024-01-12 060", "%Y-%m-%d %j"),
        ("2024- 2", "%Y-%d"),
        ("2024- 02", "%Y-%d"),
        ("2024t01", "%YT%m"),
        ("202412", "%Y%m%d"),
        ("0100 +012300.000", "%H%M %z"),
        ("2024-2023", "%Y-%Y"),
        ("2024-01-02 12:30 AM", "%Y-%m-%d %I:%M %p"),
        ("2024-01-02 12:30 PM", "%Y-%m-%d %I:%M %p"),
        ("2024-01-02 01:30 pm", "%Y-%m-%d %I:%M %p"),
        ("2024-01-02 10:20:30.5", "%Y-%m-%d %H:%M:%S.%f"),
        ("2024-01-02 10:20:30.005", "%Y-%m-%d %H:%M:%S.%f"),
        ("2024-01-02 +0800", "%Y-%m-%d %z"),
        ("2024-01-02 +08:30", "%Y-%m-%d %z"),
        ("2024-01-02 Z", "%Y-%m-%d %z"),
        ("Tue Jan 02 2024", "%a %b %d %Y"),
        ("tuesday january 2 2024", "%A %B %d %Y"),
        ("100% 2024", "100%% %Y"),
        ("2024\t  01", "%Y %m"),
        ("14:30", "%H:%M"),
        ("20240102030405", "%Y%m%d%H%M%S"),
        ("2024-01-02 13:30 PM", "%Y-%m-%d %I:%M %p"),
        ("2024-01-02 10:20:30.1234567", "%Y-%m-%d %H:%M:%S.%f"),
        ("2024-01-02 z", "%Y-%m-%d %z"),
        ("2023-02-29", "%Y-%m-%d"),
        ("1-01-01", "%Y-%m-%d"),
    ]

    fmt = "%Y-%m-%d %H:%M:%S %f %z %j %y %a %A %b %B %p %I %%"
    fmt_early = "%Y-%m-%d %H:%M:%S %f %z %j %a %A %b %B %p %I %%"
    wanted = []
    for y, m, d in dates:
        day = datetime.date(y, m, d)
        iso = day.isocalendar()
        shifted = day + datetime.timedelta(days=10, hours=5)
        back = day - datetime.timedelta(hours=1)
        parts = [
            day.isoformat(),
            day.weekday(),
            day.isoweekday(),
            iso.year,
            iso.week,
            iso.weekday,
            day.timetuple().tm_yday,
            day.toordinal(),
            shifted.isoformat(),
            back.isoformat(),
            (shifted - day).days,
            day.strftime(fmt if y >= 1900 else fmt_early),
        ]
        wanted.append(" ".join(map(str, parts)))

    for days, secs, us in deltas:
        td = datetime.timedelta(days=days, seconds=secs, microseconds=us)
        parts = [td.days, td.seconds, td.microseconds, str(td), td.total_seconds()]
        wanted.append(" ".join(map(str, [*parts, str(-td), str(td * 3), str(td * -2)])))

    for y, m, d, hh, mm, ss, us, off in datetimes:
        tz = None if off == 9999 else datetime.timezone(datetime.timedelta(minutes=off))
        dt = datetime.datetime(y, m, d, hh, mm, ss, us, tzinfo=tz)
        extra = ""
        if tz is not None:
            conv = dt.astimezone(datetime.timezone(datetime.timedelta(minutes=-330)))
            back = datetime.datetime.fromtimestamp(dt.timestamp(), tz)
            extra = f"{conv.isoformat()}|{dt.timestamp()}|{back == dt}"
        parts = [
            dt.isoformat(),
            str(dt),
            (dt + datetime.timedelta(hours=25, microseconds=7)).isoformat(),
            (dt - datetime.timedelta(minutes=90)).isoformat(),
            dt.strftime(fmt),
            extra,
        ]
        wanted.append(" ".join(parts))

    for text in iso_dates:
        try:
            wanted.append(datetime.date.fromisoformat(text).isoformat())
        except ValueError:
            wanted.append("wrong")

    for text in iso_datetimes:
        try:
            wanted.append(datetime.datetime.fromisoformat(text).isoformat())
        except ValueError:
            wanted.append("wrong")

    for text, pattern in strptime_cases:
        try:
            wanted.append(datetime.datetime.strptime(text, pattern).isoformat())
        except (ValueError, re.error):
            wanted.append("wrong")

    assert (
        lines(
            folder,
            DATETIME,
            days=dates,
            deltas=deltas,
            moments=datetimes,
            raw_dates=iso_dates,
            raw_datetimes=iso_datetimes,
            formats=strptime_cases,
        )
        == wanted
    )
def test_uuid_matches_python(folder: Path):
    names = ["", "python.org", "https://example.com/a?b=1", "café", "a" * 200]
    texts = [
        "550e8400-e29b-41d4-a716-446655440000",
        "550E8400-E29B-41D4-A716-446655440000",
        "550e8400e29b41d4a716446655440000",
        "{550e8400-e29b-41d4-a716-446655440000}",
        "urn:uuid:550e8400-e29b-41d4-a716-446655440000",
        "00000000-0000-0000-0000-000000000000",
        "not-a-uuid",
        "550e8400-e29b-41d4-a716-44665544000g",
    ]
    namespaces = [uuid.NAMESPACE_DNS, uuid.NAMESPACE_URL, uuid.NAMESPACE_OID, uuid.NAMESPACE_X500]

    wanted = []
    for ns in namespaces:
        for name in names:
            u = uuid.uuid5(ns, name)
            wanted.append(f"{u} {u.hex} {u.version}")
    for text in texts:
        try:
            u = uuid.UUID(text)
            wanted.append(f"{u} {u.version}")
        except ValueError:
            wanted.append("wrong")
    assert lines(folder, UUID, names=names, texts=texts) == wanted


HASHLIB = """
from std.hashlib import Sha256, crc32, file_sha256, hmac_sha256, md5, sha1, sha256, sha512


def _make(length: int) -> bytes:
    return bytes([(at * 37 + 13) % 256 for at in range(length)])


def main():
    for size in SIZES:
        data = _make(size)
        key = _make(size % 80)
        h = Sha256()
        for at in range(0, len(data), 17):
            h.update(data[at : at + 17])
        assert h.digest() == sha256(data).digest()
        print(
            md5(data).hexdigest(),
            sha1(data).hexdigest(),
            sha256(data).hexdigest(),
            sha512(data).hexdigest(),
            hmac_sha256(key, data).hexdigest(),
            crc32(data),
        )
    print((file_sha256(SAMPLE) or stop).hexdigest())
"""


def test_hashlib_matches_python(folder: Path):
    sizes = [0, 1, 55, 56, 63, 64, 65, 111, 112, 127, 128, 129, 150_000]
    sample_data = bytes((at * 37 + 13) % 256 for at in range(150_000))
    sample_path = folder / "sample.bin"
    sample_path.write_bytes(sample_data)

    wanted = []
    for size in sizes:
        data = bytes((at * 37 + 13) % 256 for at in range(size))
        key = bytes((at * 37 + 13) % 256 for at in range(size % 80))
        wanted.append(
            " ".join(
                [
                    hashlib.md5(data).hexdigest(),
                    hashlib.sha1(data).hexdigest(),
                    hashlib.sha256(data).hexdigest(),
                    hashlib.sha512(data).hexdigest(),
                    hmac.new(key, data, hashlib.sha256).hexdigest(),
                    str(zlib.crc32(data)),
                ]
            )
        )
    wanted.append(hashlib.sha256(sample_data).hexdigest())
    assert lines(folder, HASHLIB, sizes=sizes, sample=str(sample_path)) == wanted


PROCESS = """
from std.process import ProcessError, run


def main():
    for argv, given, extra_val, use_cwd in CASES:
        env_map = {"CARN_EXTRA": extra_val} if extra_val != "" else None
        where = WORK_DIR if use_cwd else None
        out = run(argv, input=given, cwd=where, env=env_map) or stop
        print(out.code, out.stdout.hex(), out.stderr.hex())
        print((out.stdout_text() or stop).replace("\\n", "|"))
        print((out.stderr_text() or stop).replace("\\n", "|"))
        try:
            out.check()
            print("ok")
        except ProcessError as error:
            print(f"err:{error.code}:{error.stderr.hex()}")
"""


def test_process_runs_as_in_python(folder: Path):
    py = sys.executable
    echo_args = "import sys; print('|'.join(sys.argv[1:]))"
    echo_io = (
        "import os, sys; "
        "data = sys.stdin.buffer.read(); "
        "sys.stdout.buffer.write(data + b'\\n' + os.environ.get('CARN_EXTRA', '').encode()); "
        "sys.stderr.buffer.write(b'note:' + data)"
    )
    print_cwd = "import os; print(os.getcwd())"
    fail_code = "import sys; sys.stderr.write('failed\\n'); sys.exit(7)"
    neg_code = "import sys; sys.stderr.write('neg\\n'); sys.exit(-1)"

    cases = [
        ([py, "-c", echo_args, "a b", 'c"d', "e'f", "g;h|i"], b"", "", False),
        ([py, "-c", echo_io], b"hello world", "extra-value", False),
        ([py, "-c", print_cwd], b"", "", True),
        ([py, "-c", fail_code], b"", "", False),
        ([py, "-c", neg_code], b"", "", False),
    ]

    wanted = []
    for argv, given, extra_val, use_cwd in cases:
        env_map = {**os.environ, "CARN_EXTRA": extra_val} if extra_val else None
        where = str(folder) if use_cwd else None
        ran = subprocess.run(argv, input=given, cwd=where, env=env_map, capture_output=True)
        wanted.append(f"{ran.returncode} {ran.stdout.hex()} {ran.stderr.hex()}")
        for stream in (ran.stdout, ran.stderr):
            text = stream.decode().replace("\r\n", "\n").replace("\r", "\n")
            wanted.append(text.replace("\n", "|"))
        wanted.append("ok" if ran.returncode == 0 else f"err:{ran.returncode}:{ran.stderr.hex()}")

    assert lines(folder, PROCESS, cases=cases, work_dir=str(folder)) == wanted


# Calls that have no answer, and what the program says when it stops there.
STOPS = {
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
    "quantiles([], n=3)": "at least one value",
    "quantiles([1.0], n=0)": "at least one interval",
    "correlation([1.0], [2.0])": "at least two pairs",
    "correlation([1.0, 2.0], [1.0, 1.0])": "two lists that vary",
    "linear_regression([1.0, 2.0], [2.0])": "same length",
    "linear_regression([1.0, 1.0], [1.0, 2.0])": "nonzero sum of squares",
    "linear_regression([1e-170, -1e-170], [1.0, 2.0])": "nonzero sum of squares",
    "sqrt(-1.0)": "there is no result for -1.0",
    "log(0.0)": "too large",
    "exp(1000.0)": "too large",
    "float(floor(nan()))": "",
    "float(factorial(-1))": "no factorial",
    "float(factorial(21))": "",
    "from_secs(-1).as_secs_float()": "never negative",
    "(from_secs(1) - from_secs(2)).as_secs_float()": "never negative",
    "float(len(chunked([1], 0)))": "at least one item",
    "float(choice(rng_from_seed(1), nothing))": "nothing to choose from",
    "float(len(sample(rng_from_seed(1), [1], 2)))": "at most all",
    "float(len(stringify(Json.Float(nan()))))": "no way to write",
    'float(len(write_dicts(["a"], [{"b": "1"}])))': "no column `b`",
    'float(len(center("a", 5, "")))': "one character",
    'float(len((Parser("p").parse([]) or stop).option("no") or ""))': "no option `no`",
    "float(Date(2023, 2, 29).day)": "day 29 is out of range",
    "float(Date(2024, 13, 1).month)": "month 13 is out of range",
    "float(Date(0, 1, 1).year)": "year 0 is out of range",
    "float(DateTime(2024, 1, 1, 24, 0, 0).hour)": "hour 24 is out of range",
    "float(DateTime(2024, 1, 1, 0, 0, 0, 0, 1440).hour)": "offset 1440 is out of range",
    "float(1 if DateTime(2024, 1, 1) < DateTime(2024, 1, 1, offset_minutes=0) else 0)": (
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
    'float((run(["cargo"], timeout=nan()) or stop).code)': "non-negative finite",
    'float((run(["cargo"], env={"A=B": "1"}) or stop).code)': "must not contain `=`",
    'float((run(["cargo"], env={"": "1"}) or stop).code)': "must not be empty",
    'float(len(Uuid(b"short").as_bytes()))': "a UUID has 16 bytes",
    "float(len(token_bytes(-1) or stop))": "never negative",
    "float(randbelow(0) or stop)": "upper bound must be positive",
    "float(randbelow(-5) or stop)": "upper bound must be positive",
    "float(secret_choice(nothing) or stop)": "nothing to choose from",
}

STOPPING = """
from std.cli import Parser
from std.csv import write_dicts
from std.decimal import Decimal, parse_decimal
from std.datetime import Date, DateTime, TimeDelta
from std.env import var
from std.json import Json, stringify
from std.math import exp, factorial, floor, log, nan, sqrt
from std.process import run
from std.random import choice, rng_from_seed, sample
from std.secrets import choice as secret_choice, randbelow, token_bytes
from std.seq import chunked
from std.statistics import correlation, linear_regression, mean, median, median_high, median_low
from std.statistics import mode, pstdev, pvariance, quantiles, stdev, variance
from std.text import center
from std.time import from_secs
from std.uuid import Uuid


def main():
    nothing: list[int] = []
    no_args: list[str] = []
    match int(var("CASE") or "") or stop:
CASES
        case _:
            print("begin")
"""


def test_what_has_no_answer_stops_the_program(folder: Path):
    cases = [f"        case {at}:\n            print({call})" for at, call in enumerate(STOPS)]
    program = folder / "stopping.crn"
    text = STOPPING.replace("CASES", "\n".join(cases))
    text = text.replace("(rng_from_seed(1), ", "(rng, ").replace(
        "    nothing:", "    rng = rng_from_seed(1)\n    nothing:"
    )
    program.write_text(text.lstrip(), encoding="utf-8")

    assert run(program, CASE="99")[:2] == (0, "begin\n"), run(program, CASE="99")[2]
    for at, (call, message) in enumerate(STOPS.items()):
        code, said, why = run(program, CASE=str(at))
        assert code != 0 and said == "", call
        assert message in why and "panicked" not in why, f"{call}: {why}"
