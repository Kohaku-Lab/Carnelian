"""Python-native values and unambiguous union signatures in generated bindings."""

import ast
import copy
import subprocess
import sys
from datetime import date, datetime, timedelta, timezone, tzinfo
from decimal import Decimal, localcontext
from http import HTTPStatus
from pathlib import Path
from uuid import UUID

import crates
import pytest
from test_importing import said, write

SOURCE = """from std.datetime import Date, DateTime, TimeDelta
from std.decimal import Decimal
from std.uuid import Uuid
from std.json import Json

export day, clock, span, price, key, data, optional, numbers, label, Tagged, Flag, tag to python
export nested, document to python
export raw, when, native, delivered, stamp, integer, offset, duration, words, birthdays to python

class Tagged:
    code: int | str

enum Flag:
    Done
    New(n: int)

def day(x: Date) -> Date:
    return x

def clock(x: DateTime) -> DateTime:
    return x

def offset(x: DateTime) -> int | None:
    return x.offset_minutes

def span(x: TimeDelta) -> TimeDelta:
    return x

def duration(x: TimeDelta) -> tuple[int, int, int]:
    return x.days, x.seconds, x.microseconds

def price(x: Decimal) -> Decimal:
    return x

def key(x: Uuid) -> Uuid:
    return x

def raw(x: Uuid) -> bytes:
    return x.as_bytes()

def data(x: Json) -> Json:
    return x

def nested(x: Json, n: int) -> Json:
    branch = x
    for _ in range(n):
        branch = Json.List([branch])
    return Json.List([x, branch])

def document(x: Json | Date) -> Json | Date:
    return x

def optional(x: Json | None) -> bool:
    return x is None

def integer(x: Json) -> bool:
    return x.as_int() is not None

def numbers(x: int | float | bool) -> int | float | bool:
    return x

def label(x: int | str) -> int | str:
    return x

def tag(x: Tagged | Flag | int) -> Tagged | Flag | int:
    return x

def when(x: Date | DateTime) -> Date | DateTime:
    return x

def native(x: Uuid | Decimal) -> Uuid | Decimal:
    return x

def words(x: bytes | bigint) -> bytes | bigint:
    return x

def birthdays(xs: list[Date]) -> list[Date]:
    return xs

def stamp() -> DateTime:
    return DateTime(2024, 2, 29, 11, 42, 13, 765432, -345)

def delivered() -> Decimal:
    return Decimal("-42.300")
"""


def cli(source: Path, command: str) -> subprocess.CompletedProcess:
    """The compiler invoked by a Python user."""
    return subprocess.run(
        [sys.executable, "-m", "carnelian", command, source.name],
        cwd=source.parent,
        capture_output=True,
        encoding="utf-8",
        check=False,
    )


@pytest.fixture(scope="module")
def native(tmp_path_factory):
    """A real Python module with UUID and bigint's library dependencies enabled."""
    source = tmp_path_factory.mktemp("native") / "native.crn"
    source.write_text(SOURCE, encoding="utf-8")
    rust = crates.to_rust(source)
    manifest = crates.MANIFEST.replace('["own"]', '["own", "hashlib", "random", "bigint"]')
    with pytest.MonkeyPatch.context() as context:
        context.setattr(crates, "MANIFEST", manifest)
        return crates.build_extension("native_values", rust)


def test_calendar(native):
    """A datetime is not silently shortened and a negative span keeps all three components."""
    dates = [date.min, date(2024, 2, 29), date.max]
    assert native.birthdays(dates) == dates
    assert native.day(dates[1]) == dates[1]
    with pytest.raises(TypeError):
        native.day(datetime(2020, 1, 1))
    with pytest.raises(TypeError):
        native.clock(date.min)
    for delta in (timedelta.min, timedelta.max, timedelta(microseconds=-1)):
        assert native.span(delta) == delta
        assert native.duration(delta) == (delta.days, delta.seconds, delta.microseconds)
    for minutes in (None, -1439, 0, 1439):
        zone = None if minutes is None else timezone(timedelta(minutes=minutes))
        value = datetime(2024, 2, 29, 10, 11, 12, 345678, zone)
        assert native.clock(value).isoformat() == value.isoformat()
        assert native.offset(value) == minutes
    assert native.stamp().isoformat() == "2024-02-29T11:42:13.765432-05:45"


class Fold(tzinfo):
    """A zone whose offset depends on which occurrence of a local time was supplied."""

    calls = 0

    def utcoffset(self, value):
        """The second occurrence is one hour later."""
        self.calls += 1
        return timedelta(hours=2 - value.fold)


def test_timezone(native):
    """Only one offset is observed; a sub-minute offset cannot be represented."""
    zone = Fold()
    time = datetime(2024, 10, 27, 2, 30, tzinfo=zone, fold=1)
    actual = native.clock(time)
    assert zone.calls == 1 and actual.utcoffset() == timedelta(hours=1)
    assert type(actual.tzinfo) is timezone and actual.fold == 0
    for delta in (timedelta(seconds=59), timedelta(microseconds=-1)):
        with pytest.raises(ValueError, match="whole number"):
            native.clock(time.replace(tzinfo=timezone(delta)))


class Forged(Decimal):
    """A subclass whose string does not describe its value."""

    def __str__(self):
        """A different number."""
        return "123.00"


def test_exact_values(native):
    """Decimal coefficients are never converted through float; UUID fields use network order."""
    with localcontext() as context:
        context.prec = 4
        for text in ["1.00", "-0.000", "3.23e-44", "1234567890" * 9 + ".1234"]:
            amount = Decimal(text)
            assert native.price(amount).as_tuple() == amount.as_tuple()
        assert native.delivered().as_tuple() == Decimal("-42.300").as_tuple()
    for wrong in [True, 1.0, Forged("1.00"), "1.5"]:
        with pytest.raises(TypeError):
            native.price(wrong)
    for wrong in ["NaN", "sNaN", "Infinity", "-Infinity", "1e99999999"]:
        with pytest.raises(ValueError):
            native.price(Decimal(wrong))
    for bits in [0, (1 << 127) + 12345, (1 << 128) - 1]:
        key = UUID(int=bits)
        assert native.raw(key) == bits.to_bytes(16, "big")
        assert native.key(key).int == bits
    for wrong in [str(key), key.bytes, bits]:
        with pytest.raises(TypeError):
            native.key(wrong)


def test_json(native):
    """JSON preserves integer categories and rejects cycles, not shared children."""
    child = [None, True, 1, 2**53 + 1, -(2**63), 2**63 - 1, 1.0, "é"]
    assert native.data({"a": child, "b": child}) == {"a": child, "b": child}
    assert not native.integer(True) and native.integer(1)
    assert native.data(None) is None and native.optional(None) and not native.optional(0)
    repeated = []
    for _ in range(15):
        repeated = [repeated, repeated]
    out = native.data(repeated)
    assert out[0] is out[1]
    child.append(child)
    with pytest.raises(ValueError, match="itself"):
        native.data(child)
    deep = 0
    for _ in range(65):
        deep = [deep]
    with pytest.raises(ValueError, match="deeply"):
        native.data(deep)
    with pytest.raises(OverflowError):
        native.data(2**63)
    for invalid in ({1: None}, b"text", [object()]):
        with pytest.raises(TypeError):
            native.data(invalid)
    for invalid in (float("nan"), float("inf")):
        with pytest.raises(ValueError):
            native.data([invalid])


def test_json_paths(native):
    """One copy preserves shared children across depths, not across separate conversions."""
    child = []
    obj = {"list": child}
    result = native.data([child, child, [child], obj, [obj], []])
    result[0].append(3)
    assert result[:3] == [[3], [3], [[3]]]
    assert result[0] is result[1] is result[2][0] is result[3]["list"]
    assert result[3] is result[4][0]
    assert child == result[5] == [] and native.data(child) is not child

    branch = {"child": []}
    path = branch
    for _ in range(61):
        path = [path]
    for output in [native.data([branch, path]), native.nested(branch, 61)]:
        tail = output[1]
        for _ in range(61):
            tail = tail[0]
        assert tail is output[0]
    with pytest.raises(ValueError, match="deeply"):
        native.data([branch, [path]])
    with pytest.raises(ValueError, match="deeply"):
        native.nested(branch, 62)


def test_json_exact(native):
    """Standalone JSON and its union member accept the same exact Python types."""
    assert native.document({"ok": [200]}) == {"ok": [200]}
    for value in [HTTPStatus.OK, type("Text", (str,), {})("x"), type("Rows", (list,), {})()]:
        for convert in [native.data, native.document]:
            with pytest.raises(TypeError):
                convert(value)
            with pytest.raises(TypeError):
                convert({"nested": value})


def test_unions(native):
    """The actual member selects the conversion and overflow stays visible."""
    for fn, values in [
        (native.numbers, [True, 1, 1.0]),
        (native.when, [date.max, datetime.max]),
        (native.native, [UUID(int=42), Decimal("3.10")]),
        (native.words, [2**100, b"abc"]),
        (native.tag, [native.Flag.Done, native.Flag.New(42), native.Tagged("red"), 7]),
    ]:
        for value in values:
            result = fn(value)
            assert type(result) is type(value) and result == value
    assert copy.deepcopy(native.Tagged("hello")).code == "hello"
    with pytest.raises(OverflowError):
        native.numbers(2**90)
    for bad in [True, None, 1.2]:
        with pytest.raises(TypeError):
            native.label(bad)


def test_stub(tmp_path):
    """Stubs use a recursive Python 3.11 alias and ordinary union annotations."""
    source = tmp_path / "native.crn"
    source.write_text(SOURCE, encoding="utf-8")
    result = cli(source, "stubs")
    assert result.returncode == 0, result.stderr
    stub = result.stdout
    ast.parse(stub, feature_version=(3, 11))
    assert 'JsonValue: TypeAlias = bool | int | float | str | list["JsonValue"]' in stub
    for ty, fn in [
        ("date", "day"),
        ("datetime", "clock"),
        ("timedelta", "span"),
        ("Decimal", "price"),
        ("UUID", "key"),
        ("JsonValue", "data"),
        ("int | str", "label"),
    ]:
        assert f"def {fn}(x: {ty}) -> {ty}:" in stub


def test_imported_union(tmp_path):
    """Two modules agree on their Python wrapper and the identity of the stored value."""
    write(
        tmp_path,
        goods="""export Entry, tag to python
class Entry:
    number: int

def tag(x: Entry | str) -> Entry | str:
    return x
""",
        checkout="""from .goods import Entry, tag
export read to python

def read(x: str | Entry) -> str | Entry:
    return tag(x)
""",
    )
    result, _ = said(
        tmp_path,
        """import checkout, goods
item = goods.Entry(7)
got = checkout.read(item)
assert type(got) is goods.Entry
got.number = 42
print(item.number, checkout.read("milk"))
""",
    )
    assert result == "42 milk"


def test_projected_overlap(tmp_path):
    """Ambiguous projections are rejected at export, before building Rust."""
    source = tmp_path / "ambiguous.crn"
    for ty in ["dict[bool | int, str]", "set[bool | int]"]:
        source.write_text(f"export bad to python\ndef bad(x: {ty}):\n    pass\n", encoding="utf-8")
        result = cli(source, "check")
        assert result.returncode and "keys as equal" in result.stderr, (ty, result.stderr)
    for ty in ["int | bigint", "Json | str", "Animal | Dog"]:
        source.write_text(
            f"""from std.json import Json
export bad to python
class Animal:
    hp: int
class Dog(Animal):
    tail: bool
def bad(x: {ty}):
    pass
""",
            encoding="utf-8",
        )
        result = cli(source, "check")
        assert result.returncode and "cannot tell" in result.stderr, (ty, result.stderr)
