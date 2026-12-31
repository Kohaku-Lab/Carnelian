"""Texts, bytes and collections give what the modules of Python give."""

import base64
import collections
import csv
import difflib
import hashlib
import hmac
import io
import itertools
import json
import struct
import textwrap
import urllib.parse
from pathlib import Path

from programs import lines


def test_json_files(folder: Path):
    """Compares file output with Python and distinguishes a bad file from a missing one."""
    source = folder / "input.json"
    target = folder / "output.json"
    source.write_text('{"name": "Ω"}', encoding="utf-8")
    program = """
from std.json import JsonError, read_json, write_json


def main():
    try:
        read_json(TARGET)
    except IoError:
        print("missing")
    except JsonError:
        assert False

    value = read_json(SOURCE) or stop
    write_json(TARGET, value, indent=2) or stop
    write_text(SOURCE, "[") or stop
    try:
        read_json(SOURCE)
    except JsonError:
        print("bad json")
    except IoError:
        assert False
"""
    assert lines(folder, program, source=str(source), target=str(target)) == ["missing", "bad json"]
    assert target.read_bytes() == json.dumps({"name": "Ω"}, ensure_ascii=False, indent=2).encode()


def test_csv_files(folder: Path):
    """Checks custom separators and quoted line breaks against Python's CSV reader."""
    path = folder / "names.csv"
    text = "name;note\r\nAnn;'one;two\r\nthree'\r\n"
    path.write_bytes(text.encode())
    program = """
from std.csv import read_dicts, read_rows


def main():
    print(read_rows(PATH, delimiter=";", quote="'") or stop)
    print(read_dicts(PATH, delimiter=";", quote="'") or stop)
"""
    rows = list(csv.reader(io.StringIO(text), delimiter=";", quotechar="'"))
    records = list(csv.DictReader(io.StringIO(text), delimiter=";", quotechar="'"))
    assert lines(folder, program, path=str(path)) == [str(rows), str(records)]


DIFF = r"""
from std.diff import unified_diff


def main():
    for before, after in CASES:
        print(unified_diff(before, after).replace("\r", "<CR>").replace("\n", "|"))
"""


def test_unified_diff_matches_python_for_trailing_lines_and_marks_missing_endings(folder: Path):
    cases = [("a\nb\n", "a\nB\n"), ("a\rb\r", "a\rB\r"), ("a", "b"), ("a\n", "a")]
    wanted = []
    for before, after in cases[:2]:
        wanted.append(
            "".join(
                difflib.unified_diff(
                    before.splitlines(keepends=True),
                    after.splitlines(keepends=True),
                    fromfile="before",
                    tofile="after",
                )
            )
            .replace("\r", "<CR>")
            .replace("\n", "|")
        )
    marker = r"\ No newline at end of file"
    wanted += [
        f"--- before|+++ after|@@ -1 +1 @@|-a|{marker}|+b|{marker}|",
        f"--- before|+++ after|@@ -1 +1 @@|-a|+a|{marker}|",
    ]
    assert lines(folder, DIFF, cases=cases) == wanted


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
        "1000000000000000.25",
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
from std.text import dedent, indent, last_position, position, wrap_words


def main():
    for text in TEXTS:
        print([dedent(text), indent(text, "> "), text.lstrip(), text.rstrip()])
        print([text.center(width, "*") for width in range(12)])
        print([text.rjust(7), text.ljust(7)])
        for needle in ["a", "ab", " ", "é"]:
            first, last = position(text, needle), last_position(text, needle)
            print(-1 if first is None else first, -1 if last is None else last, text.count(needle))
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
                queue.append(value)
            case 1:
                queue.appendleft(value)
            case 2:
                taken = queue.pop() if len(queue) else None
                print(taken, queue[0] if len(queue) else None, queue[-1] if len(queue) else None)
            case _:
                taken = queue.popleft() if len(queue) else None
                first = queue[1] if len(queue) > 1 else None
                print(taken, first, queue[-2] if len(queue) > 1 else None)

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


def test_hashes_match_hashlib(fixed_folder: Path):
    """Compares raw digests for empty input, UTF-8 and binary data spanning multiple blocks."""
    names = ["md5", "sha1", "sha224", "sha256", "sha384", "sha512"]
    names += ["sha3_224", "sha3_256", "sha3_384", "sha3_512", "blake2b", "blake2s"]
    data = [b"", "café ☕".encode(), bytes(range(256))]

    program = (
        f"from std.hashlib import {', '.join(names)}\n\n\ndef main():\n    for item in DATA:\n"
    )
    program += "".join(f"        print({name}(item).digest().hex())\n" for name in names)
    wanted = [hashlib.new(name, item).hexdigest() for item in data for name in names]
    assert lines(fixed_folder, program, data=data) == wanted


def test_streaming_hashes_and_hmac_match_python(folder: Path):
    """Checks every fixed digest, including HMAC with a key longer than a block."""
    program = """
from std.hashlib import Hash, hmac


def main():
    for name in NAMES:
        h = Hash(name, b"prefix")
        mac = hmac(KEY, b"prefix", name)
        for item in [h, mac]:
            item.update(DATA)
            print(item.name, item.digest_size, item.hexdigest())
"""
    names = sorted(hashlib.algorithms_guaranteed - {"shake_128", "shake_256"})
    key = bytes(range(256))
    data = key * 2
    wanted = []
    for name in names:
        message = b"prefix" + data
        for item in [hashlib.new(name, message), hmac.new(key, message, name)]:
            wanted.append(f"{item.name} {item.digest_size} {item.hexdigest()}")
    assert lines(folder, program, names=names, key=key, data=data) == wanted


def test_hash_lengths_match_hashlib(folder: Path):
    """Checks variable digests and extendable output across block boundaries."""
    program = """
from std.hashlib import blake2b, blake2s, shake_128, shake_256


def main():
    data = bytes(range(256))
    for size in range(1, 65):
        print(blake2b(data, digest_size=size).hexdigest())
        if size <= 32:
            print(blake2s(data, digest_size=size).hexdigest())
    for size in SIZES:
        print(shake_128(data).hexdigest(size), shake_256(data).hexdigest(size))
"""
    data = bytes(range(256))
    sizes = [0, 1, 32, 135, 136, 137, 167, 168, 169, 512]
    wanted = []
    for size in range(1, 65):
        wanted.append(hashlib.blake2b(data, digest_size=size).hexdigest())
        if size <= 32:
            wanted.append(hashlib.blake2s(data, digest_size=size).hexdigest())
    for size in sizes:
        hashes = [hashlib.shake_128(data), hashlib.shake_256(data)]
        wanted.append(" ".join(one.hexdigest(size) for one in hashes))
    assert lines(folder, program, data=data, sizes=sizes) == wanted


STRUCT = """
from std.bytes import ByteBuffer, ByteOrder, BytesError
from std.math import inf


def main() raise BytesError:
    for order in [ByteOrder.Little, ByteOrder.Big]:
        buffer = ByteBuffer(order)
        buffer.write_uint(255, 1) or raise
        buffer.write_uint(65535, 2) or raise
        buffer.write_int(-32768, 2) or raise
        buffer.write_uint(4294967295, 4) or raise
        buffer.write_int(-2147483648, 4) or raise
        buffer.write_uint(9223372036854775807, 8) or raise
        buffer.write_int(-9223372036854775808, 8) or raise
        buffer.write_float(-0.0, 4)
        buffer.write_float(inf, 8)
        print(list(buffer.to_bytes()))
"""


def test_byte_data_formats_match_struct(folder: Path):
    """Compares each byte order with Python's struct module."""
    values = (
        255,
        65535,
        -32768,
        4294967295,
        -2147483648,
        2**63 - 1,
        -(2**63),
        -0.0,
        float("inf"),
    )
    expected = [struct.pack(order + "B H h I i Q q f d", *values) for order in "<>"]
    assert lines(folder, STRUCT) == [str(list(data)) for data in expected]
