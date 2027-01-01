"""`carnelian run`, which builds a file and runs its `main`."""

import os
import socket
import subprocess
import sys
import tempfile
import time
from collections.abc import Iterator
from pathlib import Path

import pytest


@pytest.fixture
def folder() -> Iterator[Path]:
    """An empty folder that is gone after the test."""
    with tempfile.TemporaryDirectory() as made:
        yield Path(made)


def run(folder: Path, program: str, given: str = "", *flags: str) -> tuple[int, str, str]:
    """The exit code of a program that is run with these flags, and what it writes."""
    (folder / "main.crn").write_text(program, encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", *flags, "main.crn"],
        cwd=folder,
        input=given,
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    return ran.returncode, ran.stdout, ran.stderr


def test_rust_string_destination(folder: Path):
    """Reads append UTF-8 bytes; text extracted before a later read is a snapshot."""
    source = """from rust.std.io import BufRead, Read, Cursor
from rust.std.string import String


def main():
    body = String()
    body.push_str("start:")
    data = Cursor("π\\nabc".encode())
    a = data.read_line(body) or stop
    first = str(body)
    b = data.read_to_string(body) or stop
    c = data.read_line(body) or stop
    print(a, b, c, first, str(body))
"""
    assert run(folder, source) == (0, "3 3 0 start:π\n start:π\nabc\n", "")
    code, out, why = run(
        folder, source.replace('body = String()\n    body.push_str("start:")', 'body = ""')
    )
    assert code != 0 and not out
    assert "body = String()" in why and "str(body)" in why


def test_atomic_counter_and_explicit_drop(folder: Path):
    """Shared state, ordering checks, and discarding a Copy result exactly once."""
    source = """from rust.std.sync import Arc
from rust.std.sync.atomic import AtomicI64, AtomicBool, Ordering
from rust.std.mem import drop as release


def read(counter: Arc[AtomicI64], order: Ordering) -> int:
    return counter.load(order)


def main():
    counter = Arc(AtomicI64(4))
    other = counter
    release(other.fetch_add(3, Ordering.Relaxed))
    print(read(counter, Ordering.Acquire))
    print(AtomicBool(True).load(Ordering.SeqCst))
    other.store(8, Ordering.Release)
    print(counter.load(Ordering.Relaxed))
"""
    code, out, err = run(folder, source)
    assert (code, out) == (0, "7\nTrue\n8\n"), err

    invalid = source.replace("store(8, Ordering.Release)", "store(8, Ordering.Acquire)")
    code, _, err = run(folder, invalid)
    assert code != 0 and "`store` cannot use the `Acquire` ordering" in err
    code, _, err = run(folder, source.replace("Ordering.Acquire", "Ordering.Release"))
    assert code != 0 and "main.crn:7: invalid atomic ordering" in err


def test_templates_hold_values_across_files(folder: Path):
    """Segments include both ends, and each value is evaluated once in source order."""
    (folder / "labels.crn").write_text(
        '''trait Named:
    def label(self) -> str


def show(page: Template[any Named]):
    for value in page.values:
        print(value.label())


def title(n: int) -> Template[int | str]:
    return t"""{{
{n}{'tea'}
}}"""
''',
        encoding="utf-8",
    )
    program = """from .labels import Named, show, title


class Count(Named):
    n: int

    def label(self) -> str:
        return str(self.n)


def number(n: int) -> int:
    print(n)
    return n


def main():
    page = t"{number(2)}{number(1)}{3.5}{None}"
    print(page.strings, page.values)
    label = title(3)
    print(label.strings, label.values)
    print(t"{label.values[0]}{1}".values)
    xs = []
    nested: Template[list[int]] = t"{xs}"
    print(nested.values)
    empty: Template[str] = t"menu"
    print(empty.strings, empty.values)
    show(t"{Count(4)}")
"""
    expected = (
        "2\n1\n['', '', '', '', ''] [2, 1, 3.5, None]\n"
        "['{\\n', '', '\\n}'] [3, 'tea']\n[3, 1]\n[[]]\n['menu'] []\n4\n"
    )
    assert run(folder, program) == (0, expected, "")


def test_optional_values_convert_only_when_present(folder: Path):
    """A conversion through a trait uses the same rule in calls, defaults and templates."""
    program = """trait Named:
    def name(self) -> str


implement Named for int:
    def name(self) -> str:
        return str(self)


def read(n: int) -> int | None:
    print(n)
    return None if n == 0 else n


class Row:
    value: any Named | None = read(9)


def show(one: any Named | None) -> str:
    return "-" if one is None else one.name()


def label(one: int | None) -> any Named | None:
    return one


def example(n: int | None):
    page: Template[any Named | None] = t"{n}"
    xs: list[any Named | None] = [n]
    xs.append(n)
    row = Row(n)
    print(show(page.values[0]), show(row.value), show(xs[1]), show(label(n)))
    value: float | None = n
    print(value)


def main():
    example(7)
    example(None)
    print(show(read(4)), show(read(0)), show(Row().value))
"""
    expected = "7 7 7 7\n7.0\n- - - -\nNone\n4\n0\n9\n4 - 9\n"
    assert run(folder, program) == (0, expected, "")


def test_a_saved_template_fits_each_possible_value(folder: Path):
    """Converting a union reads the source once and keeps the original objects."""
    program = """trait Named:
    def label(self) -> str


class Player(Named):
    hp: int

    def label(self) -> str:
        return str(self.hp)


implement Named for str:
    def label(self) -> str:
        return self


type Page = Template[any Named | None]


def read(p: Player) -> Template[Player | str | None]:
    print("read")
    return t"{p} is {'ready'}{None}"


def show(page: view Page):
    for value in page.values:
        print("-" if value is None else value.label())


def main():
    p = Player(1)
    source = read(p)
    saved: Page = source
    p.hp = 4
    show(saved)
    show(read(p))
    print(source.strings, len(source.values))
"""
    expected = "read\n4\nready\n-\nread\n4\nready\n-\n['', ' is ', '', ''] 3\n"
    assert run(folder, program) == (0, expected, "")


def test_template_holes_keep_the_original_objects(folder: Path):
    """Changing a slot leaves the old handle with the template; a deep copy shares nothing."""
    program = """class Player:
    hp: int


def replace_first(mutable xs: list[Player]) -> Player:
    xs[0] = Player(2)
    return xs[0]


def main():
    one = Player(1)
    xs = [one]
    p = t"{xs[0]}{replace_first(xs)}{one}"
    q = clone(p)
    q.values[0].hp += 4
    items = list(p.values)
    items[0].hp += 2
    items[0] = Player(9)
    print(p.values[0].hp, p.values[1].hp, q.values[2].hp, one.hp)
"""
    assert run(folder, program) == (0, "3 2 5 3\n", "")


def test_url_edits_with_unit_errors(folder: Path):
    """Normalize a link in place and stop at the call that rejects an edit."""
    program = """from rust.url import Url


def normalize(raw: str) -> str:
    url = Url.parse(raw) or stop
    url.set_scheme("https") or stop
    url.set_username("") or stop
    url.set_password(None) or stop
    url.set_port(8443) or stop
    url.set_fragment(None)
    return str(url)


def main():
    print(normalize("http://guest:public@shop.test:8000/list?q=tea#offers"))
"""
    assert run(folder, program) == (0, "https://shop.test:8443/list?q=tea\n", "")
    assert run(folder, program.replace("8443", "None")) == (0, "https://shop.test/list?q=tea\n", "")
    code, _, error = run(folder, program.replace('"https"', '"bad scheme"'))
    assert code != 0 and "main.crn:6: set_scheme failed" in error, error
    code, _, error = run(folder, program.replace("8443", "65536"))
    assert code != 0 and "main.crn:9: 65536 does not fit here" in error, error
    for suffix in ["", " or raise"]:
        code, _, error = run(folder, program.replace("8443) or stop", "8443)" + suffix))
        assert code != 0 and "url.set_port(8443) or stop" in error, error
        assert error.count("main.crn:") == 1, error


def test_csv_totals_by_header(folder: Path):
    """The stored header stays available after reading records in either column order."""
    program = """from rust.csv import Reader
from rust.std.io import stdin


def main():
    reader = Reader.from_reader(stdin())
    header = reader.headers() or stop
    column = 0
    while column < header.len() and header.get(column) != "qty":
        column += 1
    assert column < header.len()
    total = 0
    for row in reader.records() or stop:
        cell = row.get(column)
        assert cell is not None
        total += int(cell) or stop
    name = header.get(column)
    assert name is not None
    print(name, total)
"""
    for data in ["name,qty\ntea,3\nmilk,2\n", "qty,name\n3,tea\n2,milk\n"]:
        assert run(folder, program, data) == (0, "qty 5\n", "")
    code, _, error = run(folder, program.replace("column = 0", "header.clear()\n    column = 0"))
    assert code != 0 and "only lent" in error, error


def test_async_log_lines(folder: Path):
    """Read a log one line at a time, including empty lines and a final unterminated line."""
    program = """from rust.tokio.fs import File
from rust.tokio.io import AsyncBufReadExt, BufReader


async def main():
    file = await File.open("access.log") or stop
    reader = BufReader(file)
    lines = reader.lines()
    count = 0
    while True:
        line = await lines.next_line() or stop
        if line is None:
            break
        count += 1
        if line.startswith("ERROR "):
            print(count, line)
    print(count)
"""
    log = folder / "access.log"
    log.write_bytes(b"INFO start\r\n\r\nERROR timeout\r\nERROR unavailable")
    assert run(folder, program) == (0, "3 ERROR timeout\n4 ERROR unavailable\n4\n", "")
    log.write_bytes(b"ERROR first\n\xff\nERROR last\n")
    code, out, error = run(folder, program)
    assert code != 0 and out == "1 ERROR first\n" and "main.crn:11" in error, error


def test_read_json_catalog_views(folder: Path):
    """Read an optional array and look up fields without copying the array or each object."""
    program = """from rust.serde_json import from_str, Value


def main():
    source = '[{"name":"tea"},{"name":"milk"},{"price":2},null]'
    document = from_str[Value](source) or stop
    items = document.as_array()
    if items is not None:
        for item in items:
            fields = item.as_object()
            if fields is not None:
                name = fields.get("name")
                if name is not None:
                    print(name.as_str())
        print(len(items))
"""
    assert run(folder, program) == (0, "tea\nmilk\n4\n", "")
    made = subprocess.check_output(
        [sys.executable, "-m", "carnelian", "build", "main.crn"], cwd=folder, encoding="utf-8"
    )
    assert ".as_array().map(Vec::as_slice)" in made
    assert "to_vec" not in made and ".clone" not in made
    code, _, error = run(folder, program.replace('fields.get("name")', "fields.get(0)"))
    assert code != 0 and "str" in error and "int" in error, error


def test_crate_ordering_requires_ord_for_sorting_and_keys(folder: Path):
    """Use Ord for reduction and sorting, including a computed key and non-Copy contents."""
    program = """from rust.std.cmp import Reverse


def main():
    many = [Reverse(2), Reverse(9)]
    print(Reverse(1) > Reverse(2), max(many)[0], sorted(many)[0][0])
    print(sorted([3, 9], key=lambda n: Reverse(n)))
    many.sort()
    print(many[0][0], min(many)[0])
    words = [Reverse("tea"), Reverse("zoo")]
    print(sorted(words)[0][0], max(words)[0])
    print(Reverse(1.0) > Reverse(2.0))
"""
    assert run(folder, program) == (0, "True 2 9\n[9, 3]\n9 9\nzoo tea\nTrue\n", "")
    partial = "    print(sorted([1.0, 2.0], key=lambda n: Reverse(n)))\n"
    code, _, error = run(folder, program + partial)
    assert code != 0 and "Reverse[float] has no order" in error, error


def test_rust_tuple_fields_share_their_owner_and_pattern_binding(folder: Path):
    """Only a mutable argument can change a list reached through a Rust tuple struct."""
    program = """from rust.std.cmp import Reverse


def add(mutable row: list[int]):
    row.append(3)


def change(mutable item: Reverse[list[int]]):
    item[0] = [5, 8]
    item[0][1] = 2
    add(item[0])
    item[0].append(4)


def main():
    box = Reverse([1])
    match box:
        case Reverse(row):
            row.append(2)
    print(box[0])
    change(box)
    print(box[0])
"""
    assert run(folder, program) == (0, "[1, 2]\n[5, 2, 3, 4]\n", "")
    before, body = program.split("def change(mutable item: Reverse[list[int]]):\n")
    for mutation in body.split("\n\n")[0].splitlines():
        source = before + f"def change(item: Reverse[list[int]]):\n{mutation}\n"
        code, _, error = run(folder, source)
        assert code != 0 and "belongs to the caller, who would see the change" in error, error
    conflict = program.replace("row.append(2)", "box[0].append(2)\n            print(row)")
    assert run(folder, conflict) == (0, "[1, 2]\n[1, 2]\n[5, 2, 3, 4]\n", "")


def test_serde_collections_keep_their_order_and_check_their_items(folder: Path):
    """A single file enables Serde for ordered collections, including fields of a record."""
    program = """from rust.serde import Deserialize, Serialize
from rust.serde_json import from_str, to_string


@derive(Deserialize, Serialize)
class User:
    name: str


@derive(Deserialize, Serialize)
class Group:
    names: set[str]


def main():
    users = from_str[list[User]]('[{"name":"tea"}]') or stop
    print(users[0].name)
    prices = from_str[dict[str, int]]('{"z":3,"a":1,"z":2}') or stop
    print(to_string(prices) or stop)
    items = from_str[set[str]]('["z","a","z"]') or stop
    print(to_string(items) or stop)
    group = from_str[Group]('{"names":["z","z","a"]}') or stop
    print(to_string(group) or stop)
"""
    expected = 'tea\n{"z":2,"a":1}\n["z","a"]\n{"names":["z","a"]}\n'
    code, output, error = run(folder, program)
    assert (code, output, error) == (0, expected, ""), error
    invalid = program.replace("@derive(Deserialize, Serialize)", "@derive(Serialize)", 1)
    code, _, error = run(folder, invalid)
    assert code != 0 and "Deserialize" in error and "list[User]" in error, error


def test_imported_extension_traits_and_range_arguments(folder: Path):
    """Use imported methods on a generator and await an unnamed write future on loopback."""
    program = """from rust.rand import RngExt, rng
from rust.chrono import Datelike, Utc
from rust.tokio.io import AsyncWriteExt
from rust.tokio.net import TcpStream


async def main():
    generator = rng()
    for _ in range(20):
        die = generator.random_range(range(1, 7))
        assert 1 <= die <= 6
    print(generator.random_range(range(1)), generator.random_bool(0.5) in [True, False])
    print(Utc.now().year() > 2000)
    stream = await TcpStream.connect("127.0.0.1:PORT") or stop
    await stream.write_all(b"hello") or stop
"""
    with socket.create_server(("127.0.0.1", 0)) as listener:
        listener.settimeout(5)
        source = program.replace("PORT", str(listener.getsockname()[1]))
        code, output, error = run(folder, source)
        assert (code, output, error) == (0, "0 True\nTrue\n", ""), error
        client, _ = listener.accept()
        with client, client.makefile("rb") as reply:
            assert reply.read() == b"hello"

    one = "from rust.rand import RngExt, rng\n\n"
    one += "def main():\n    print(rng().random_range(range(1, 7)))\n"
    code, _, error = run(folder, one.replace("range(1, 7)", "range(1, 7, 2)"))
    assert code != 0 and "without a step" in error and error.count("main.crn:") == 1, error
    code, _, error = run(folder, one.replace("RngExt, rng", "rng"))
    assert code != 0 and "`random_range` comes from the trait `RngExt`" in error, error
    assert "from rust.rand import RngExt" in error and error.count("main.crn:") == 1, error


def test_blanket_traits_use_the_actual_type(folder: Path):
    """String satisfies Any and the type of the reference comes from the caller."""
    program = """from rust.clap import Arg, Command


def main():
    name = Arg("name").long("name").required(True)
    values = Command("greet").arg(name).get_matches_from(["greet", "--name", "tea"])
    found = values.get_one[str]("name")
    assert found is not None
    print(found)
"""
    assert run(folder, program) == (0, "tea\n", "")


def test_byte_array_arguments_have_the_required_length(folder: Path):
    """Check fixed arrays at the literal or, for a parameter, at the call site."""
    program = """from rust.uuid import Uuid


def checked(data: bytes) -> bytes:
    return Uuid.from_bytes(data).into_bytes()


def main():
    item = Uuid.from_bytes(b"0123456789abcdef")
    print(item, item.as_bytes().hex())
    print(checked(b"9876543210abcdef").hex())
"""
    expected = "30313233-3435-3637-3839-616263646566 30313233343536373839616263646566\n"
    expected += "39383736353433323130616263646566\n"
    assert run(folder, program) == (0, expected, "")
    code, output, error = run(folder, program.replace("0123456789abcdef", "abc"))
    assert code != 0 and output == "" and "type: expected 16 bytes, got 3" in error, error
    code, output, error = run(folder, program + '    print(checked(b"abc"))\n')
    assert code != 0 and output == expected and "main.crn:5: expected 16 bytes, got 3" in error


def test_caught_rust_error_keeps_its_type(folder: Path):
    """A crate error can be displayed, compared and matched, but is not already a string."""
    program = """from rust.url import Url, ParseError as UrlError


def main():
    try:
        Url.parse("http://[:::1]")
    except UrlError as problem:
        print(problem, str(problem))
        print(problem == UrlError.InvalidIpv6Address)
        match problem:
            case UrlError.InvalidIpv6Address:
                print("bad address")
            case _:
                print("other")
"""
    message = "invalid IPv6 address"
    assert run(folder, program) == (0, f"{message} {message}\nTrue\nbad address\n", "")
    code, _, error = run(folder, program.replace("str(problem)", "problem.upper()"))
    assert code != 0 and "has no `upper`" in error, error


def test_crate_values_and_opaque_iterators_feed_loops(folder: Path):
    """An owned directory walk and a borrowed group produce items without collecting them."""
    (folder / "pages").mkdir()
    (folder / "pages/tea.txt").write_text("tea", encoding="utf-8")
    program = """from rust.clap import ArgGroup
from rust.walkdir import WalkDir


def main():
    group = ArgGroup("inputs").arg("src").arg("dst")
    for arg in group.get_args():
        print(str(arg))
    for entry in WalkDir("pages") or stop:
        print(entry.path().display())
"""
    expected = f"src\ndst\npages\n{Path('pages/tea.txt')}\n"
    assert run(folder, program) == (0, expected, "")
    code, _, error = run(folder, program.replace(" or stop", ""))
    assert code != 0 and "or stop" in error, error
    code, _, error = run(folder, program + "    kept = group.get_args()\n")
    assert code != 0 and "for one in group.get_args():" in error, error


def test_a_temporary_loan_ends_with_its_expression(folder: Path):
    """An immediate result may borrow a temporary; one kept for the next line may not."""
    program = """from rust.regex import Regex
from rust.url import Url


def main():
    url = Url.parse("https://example.test/") or stop
    domain = url.host()
    assert domain is not None
    print(domain.to_string())
    word = Regex("ab") or stop
    print(word.find(" abc ".strip()) is not None)
"""
    assert run(folder, program) == (0, "example.test\nTrue\n", "")
    borrowed = """    host = url.host()
    assert host is not None
    url.set_host("other.test") or stop
    print(host.to_string())
"""
    code, _, error = run(folder, program + borrowed)
    assert code != 0 and "`host` still looks into `url`" in error, error

    kept = '    found = word.find(" abc ".strip())\n    print(found is not None)\n'
    code, _, error = run(folder, program + kept)
    assert code != 0 and "has no name that stays" in error, error


def test_csv_records_stream_from_stdin(folder: Path):
    """A record is used before the next row, including when that row is malformed."""
    program = """from rust.csv import Reader
from rust.std.io import stdin


def main():
    reader = Reader.from_reader(stdin())
    for row in reader.records() or stop:
        name = row.get(0)
        assert name is not None
        age = row.get(1)
        assert age is not None
        print(name, age)
"""
    data = "name,age\nRay,2\n"
    assert run(folder, program, data + "Sue,5\n") == (0, "Ray 2\nSue 5\n", "")
    code, out, error = run(folder, program, data + "Sue\nAda,6\n")
    assert code != 0 and out == "Ray 2\n", error
    assert "main.crn:7" in error and "record 2" in error and "1 fields" in error, error


def test_deprecated_rust_types_and_constants_are_not_exposed(folder: Path):
    """A method or constant on a deprecated type can itself appear current."""
    dated = "from rust.chrono import Date\n\ndef main():\n    print(1)\n"
    code, _, error = run(folder, dated)
    assert code != 0 and "outdated" in error, error
    constant = "from rust.chrono import NaiveDateTime\n\n"
    constant += "def main():\n    print(NaiveDateTime.UNIX_EPOCH)\n"
    code, _, error = run(folder, constant)
    assert code != 0 and "has no public constant `UNIX_EPOCH`" in error, error


def test_a_handled_must_use_result_needs_a_name_or_an_explicit_discard(folder: Path):
    """Ignoring a directory handle does not ignore whether opening it succeeded."""
    program = """from rust.tokio.fs import read_dir


async def main():
    await read_dir(".") or stop
    print("opened")
"""
    code, _, error = run(folder, program)
    assert code != 0 and "streams do nothing unless polled" in error, error
    assert 'one = await read_dir(".") or stop' in error and "or drop it on purpose: _ =" in error
    passing = program.replace("main():", "main() raise IoError:").replace("or stop", "or raise")
    code, _, error = run(folder, passing)
    assert code != 0 and 'one = await read_dir(".") or raise' in error, error
    explicit = program.replace("await read_dir", "_ = await read_dir")
    assert run(folder, explicit) == (0, "opened\n", "")
    code, output, error = run(folder, explicit.replace('"."', '"absent"'))
    assert code != 0 and output == "" and "main.crn:5" in error, error


def test_unread_underscore_drops_a_permit_while_a_named_guard_keeps_it(folder: Path):
    """A deliberate discard releases a resource at the end of the statement."""
    program = """from rust.tokio.sync import Semaphore


def main():
    lock = Semaphore(1)
    _ = lock.try_acquire() or stop
    print(lock.available_permits())
"""
    assert run(folder, program) == (0, "1\n", "")
    assert run(folder, program.replace("_ =", "guard =")) == (0, "0\n", "")
    code, _, error = run(folder, program.replace("_ = ", ""))
    assert code != 0 and "SemaphorePermit` must be used" in error, error
    assert run(folder, "def main():\n    _ = 7\n    print(_)\n") == (0, "7\n", "")


def test_discarded_assignments_are_independent(folder: Path):
    """An unread underscore keeps neither the preceding type nor an alias to the source."""
    program = """from rust.regex import Regex


def made() -> int:
    print("made")
    return 3


def main():
    _ = made()
    word = Regex("aa") or stop
    _ = word.is_match("aa")
    row = [1]
    _ = row
    row.append(2)
    print(row)
"""
    assert run(folder, program) == (0, "made\n[1, 2]\n", "")


def test_unread_underscores_in_patterns_keep_no_binding(folder: Path):
    """Discarded fields do not acquire the type or aliases of earlier discards."""
    program = """def two() -> tuple[int, str]:
    return 1, "a"


def read():
    n, _ = two()
    print(n, _)


def main():
    n, _ = two()
    _, s = two()
    print(n, s)
    (a, _), _ = (two(), True)
    b, *_ = (1, "a", True)
    c, *_ = (2,)
    d, *_ = [3, 4, 5]
    print(a, b, c, d)
    for _ in range(2):
        _ = [3]
    for k, _ in {"k": [5]}.items():
        print(k)
    row = [1]
    _, label = (row, "row")
    row.append(2)
    match (1, row):
        case (_, _):
            print(label, row)
    read()
"""
    assert run(folder, program) == (0, "1 a\n1 1 2 3\nk\nrow [1, 2]\n1 a\n", "")
    short = program.replace("d, *_ = [3, 4, 5]", "d, *_, last = [3]")
    code, _, error = run(folder, short)
    assert code != 0 and "not enough items to unpack" in error, error


def test_tuple_struct_index_checks_the_rust_integer_width(folder: Path):
    """Axis takes usize, and its projected or matched field reads back as an int."""
    program = """from rust.ndarray import Axis


def index(axis: Axis) -> int:
    return axis[0]


def position(axis: Axis) -> int:
    match axis:
        case Axis(0):
            return 0
        case Axis(n):
            return n + 2


def main():
    print(index(Axis(0)), position(Axis(3)), position(Axis(0)))
"""
    assert run(folder, program) == (0, "0 5 0\n", "")
    code, out, error = run(folder, program + "    print(index(Axis(-1)))\n")
    assert code != 0 and out == "0 5 0\n" and "main.crn:18: -1 does not fit here" in error, error


def test_public_unit_struct_is_a_value_and_a_type(folder: Path):
    """Utc can receive trait methods, supply a borrowed argument and call its own functions."""
    program = """from rust.chrono import DateTime, TimeZone, Utc


class Visit:
    who: str
    at: DateTime[Utc]


def main():
    days = [Utc.with_ymd_and_hms(2026, m, 1, 0, 0, 0).unwrap() for m in [3, 1, 2]]
    print(sorted(days)[0].to_rfc3339())
    visits = [Visit("a", days[0]), Visit("b", days[1])]
    print([v.who for v in sorted(visits, key=lambda v: v.at)], max(days) > min(days))
    day = Utc.timestamp_opt(5, 0).unwrap()
    restored = day.naive_utc().and_local_timezone(Utc).unwrap()
    print(day.with_timezone(Utc) == day, restored.timestamp())
    print(Utc.now().year() > 2000)
"""
    expected = "2026-01-01T00:00:00+00:00\n['b', 'a'] True\nTrue 5\nTrue\n"
    code, output, error = run(folder, program)
    assert (code, output, error) == (0, expected, ""), error
    code, _, error = run(folder, program.replace("with_timezone(Utc)", "with_timezone(Utc())"))
    assert code != 0 and "omit the parentheses: Utc" in error, error


def test_datetime_order_uses_the_offset_trait_bounds(folder: Path):
    """The Clone and Copy implementations require the time zone's associated offset type."""
    program = """from rust.chrono import DateTime, Utc


def order(mutable values: list[DateTime[Utc]]):
    values.sort()


def main():
    later = DateTime.from_timestamp(9, 0)
    assert later is not None
    first = DateTime.from_timestamp(3, 0)
    assert first is not None
    times = [later, first]
    order(times)
    print(times[0].timestamp(), times[1].timestamp(), later.timestamp())
"""
    assert run(folder, program) == (0, "3 9 9\n", "")


def test_crate_arithmetic_uses_both_operand_types(folder: Path):
    """The operator's Rust output and integer width apply in either direction."""
    program = """from rust.std.time import Duration as Span
from rust.std.num import Wrapping
from rust.chrono import Duration


def times(n: int) -> int:
    return (n * Span.from_secs(3)).as_secs()


def main():
    a = Wrapping(13)
    b = Wrapping(4)
    print((a / b)[0], (a % b)[0], (-a)[0], (a * b)[0], 13 / 4)
    x = Span.from_secs(3)
    x *= 5
    print((x / 3).as_secs(), times(3), (2 * x).as_secs())
    y = Duration.days(2)
    y += Duration.days(1)
    print((y * 2).num_days(), (-y).num_days())
"""
    assert run(folder, program) == (0, "3 1 -13 52 3.25\n5 9 30\n6 -3\n", "")
    code, _, error = run(folder, program.replace("a / b", "a // b"))
    assert code != 0 and "use Rust division: /" in error, error
    code, _, error = run(folder, program.replace("times(3)", "times(-1)"))
    assert code != 0 and "-1 does not fit here" in error, error


def test_crate_unwrap_hints(folder: Path):
    """Rust extraction methods get one repair each, without hiding real methods."""
    program = """from rust.chrono import NaiveDate
from rust.regex import Regex


def main():
    print(NaiveDate.from_ymd_opt(2026, 2, 30).unwrap())
    print(NaiveDate.from_ymd_opt(2026, 3, 1).expect("day"))
    print(NaiveDate.from_ymd_opt(2026, 4, 1).unwrap_or(None))
    print(Regex("x").unwrap())
    print(Regex("y").expect("match"))
    print(Regex("z").unwrap_or(None))
"""
    code, _, error = run(folder, program)
    assert code != 0 and error.count(" or stop") == 4, error
    assert error.count("main.crn:") == 6, error
    assert "if one is not None else None" in error and "except:" in error, error


def test_crate_aliases_arithmetic_and_projected_bounds(folder: Path):
    """Read an alias and use the offset's Display implementation across a year boundary."""
    program = """from rust.chrono import DateTime, Datelike, Duration, TimeZone, Utc


def first_of(year: int, month: int) -> DateTime[Utc]:
    return Utc.with_ymd_and_hms(year, month, 1, 0, 0, 0).unwrap()


def main():
    start = first_of(2026, 12)
    step: Duration = Duration.days(31)
    later = start + step
    print(later.year(), later.month(), (later - start).num_days())
    print(start < later, start == first_of(2026, 12))
    print({start.to_rfc3339(): 1})
    zone = Utc
    print(zone.timestamp_opt(0, 0).unwrap().format("%Y/%m/%d").to_string())
"""
    expected = "2027 1 31\nTrue True\n{'2026-12-01T00:00:00+00:00': 1}\n1970/01/01\n"
    code, output, error = run(folder, program)
    assert (code, output, error) == (0, expected, ""), error
    code, _, error = run(folder, program.replace("start + step", "start + start"))
    assert code != 0 and "cannot combine DateTime[Utc] and DateTime[Utc]" in error, error


def test_a_single_concrete_impl_can_supply_the_owner_type(folder: Path):
    """Reader.from_path and DateTime.from_timestamp belong to specific Rust types."""
    (folder / "people.csv").write_text("name,age\nRay,2\nSue,5\n", encoding="utf-8")
    program = """from rust.csv import Reader
from rust.chrono import DateTime


def main():
    reader = Reader.from_path("people.csv") or stop
    epoch = DateTime.from_timestamp(0, 0)
    assert epoch is not None
    print(reader.has_headers(), epoch.timestamp())
"""
    assert run(folder, program) == (0, "True 0\n", "")


def test_a_command_accepts_flags_and_text_arguments(folder: Path):
    """Pass an Arg itself, a character, a Rust enum and a list of strings to clap."""
    program = """from rust.clap import Arg, ArgAction, Command


def greet(args: list[str]):
    name = Arg("name").help("who to greet").required(True)
    loud = Arg("loud").long("loud").short('l').action(ArgAction.SetTrue)
    command = Command("greet").about("Says hello").arg(name).arg(loud)
    found = command.get_matches_from(args)
    print(found.get_flag("loud"), found.contains_id("name"))


def main():
    greet(["greet", "Ann", "--loud"])
    greet(["greet", "Ann", "-l"])
    greet(["greet", "Ann"])
"""
    assert run(folder, program) == (0, "True True\nTrue True\nFalse True\n", "")
    for invalid in ("''", "'ll'", "args[0]"):
        code, _, error = run(folder, program.replace("'l'", invalid))
        assert code != 0 and "one-character literal" in error, error


def test_a_recursive_crate_enum_can_have_an_unavailable_variant(folder: Path):
    """Each supported variant stands alone; unavailable variants need a fallback."""
    program = """from rust.serde_json import Value


def kind(value: Value) -> str:
    match value:
        case Value.Null:
            return "nothing"
        case Value.Bool(yes):
            return f"bool {yes}"
        case Value.String(text):
            return "text " + text
        case Value.Array(items):
            return f"{len(items)} items"
        case Value.Number(_):
            return "number"
        case _:
            return "other"


def main():
    values = [Value.Null, Value.Bool(True), Value.String("a"), Value.Array([Value.Null])]
    print([kind(one) for one in values])
"""
    assert run(folder, program) == (0, "['nothing', 'bool True', 'text a', '1 items']\n", "")
    code, _, error = run(folder, program.replace("case _:", "case Value.Object(_):"))
    assert code != 0 and "`Value.Object` cannot be used" in error, error
    code, _, error = run(folder, program.replace('        case _:\n            return "other"', ""))
    assert code != 0 and "case _:" in error, error


def test_rust_variants_are_values_and_patterns(folder: Path):
    """Closed enums allow full matches and open enums require a fallback."""
    program = """from rust.std.net import Shutdown
from rust.clap import ArgAction


def describe(which: Shutdown) -> str:
    match which:
        case Shutdown.Read:
            return "read"
        case Shutdown.Write:
            return "write"
        case Shutdown.Both:
            return "both"


def enabled(action: ArgAction) -> bool:
    match action:
        case ArgAction.SetTrue:
            return True
        case _:
            return False


def main():
    flag = Shutdown.Both
    print(describe(flag), flag == Shutdown.Both)
    print(enabled(ArgAction.SetTrue), enabled(ArgAction.Count))
"""
    assert run(folder, program) == (0, "both True\nTrue False\n", "")
    others = ["Set", "Append", "SetFalse", "Count", "Help", "HelpShort", "HelpLong", "Version"]
    cases = " | ".join(f"ArgAction.{name}" for name in others)
    code, _, error = run(folder, program.replace("case _:", f"case {cases}:"))
    assert code != 0 and "case _:" in error, error


def test_arguments_can_choose_an_anonymous_trait_parameter(folder: Path):
    """A flag accepts static text while its help also accepts an owned String."""
    program = """from rust.clap import Arg


def make(help: str) -> Arg:
    return Arg("report").long("report").help(help)


def main():
    arg = make("write a report")
    name = arg.get_long()
    assert name is not None
    print(name)
    help = arg.get_help()
    assert help is not None
    print(str(help))
"""
    assert run(folder, program) == (0, "report\nwrite a report\n", "")
    code, _, error = run(folder, program.replace('long("report")', "long(help)"))
    assert code != 0 and "a string literal or Str" in error, error


def test_a_re_export_keeps_the_traits_of_the_original_crate(folder: Path):
    """The status can be copied, displayed and compared, and a bad code raises its own error."""
    program = """from rust.reqwest import StatusCode


def main():
    status = StatusCode.from_u16(404) or stop
    print(status == StatusCode.NOT_FOUND, str(status))
    print(clone(status).as_u16(), status.as_u16())
    print(StatusCode.from_u16(99).as_u16() or stop)
"""
    code, out, error = run(folder, program)
    assert code != 0 and out == "True 404 Not Found\n404 404\n", error
    assert "invalid status code" in error.lower()


def test_rust_constants_belong_to_their_types(folder: Path):
    """Use constants as arguments, values, receivers and operands of a guard."""
    program = """from rust.std.net import Ipv4Addr as IP
from rust.std.time import Duration


def local(address: IP) -> bool:
    match address:
        case value if value == IP.LOCALHOST:
            return True
        case _:
            return False


def main():
    wait = Duration.ZERO
    print(wait.as_secs(), IP.BITS, IP.LOCALHOST.is_loopback())
    print(local(IP.LOCALHOST), local(IP.BROADCAST))
"""
    assert run(folder, program) == (0, "0 32 True\nTrue False\n", "")


def test_writing_text_and_bytes_through_as_ref(folder: Path):
    """Named and anonymous AsRef bounds both accept UTF-8 text and binary data."""
    program = r"""from rust.std.fs import write as save
from rust.tokio.fs import write


async def main():
    text = "茶 🫖"
    data = b"\x00\xff7"
    await write("tea.txt", text) or stop
    await write("tea.bin", data) or stop
    save("first.txt", text) or stop
    save("first.bin", data) or stop
    print(text, len(data))
"""
    assert run(folder, program) == (0, "茶 🫖 3\n", "")
    for stem in ("tea", "first"):
        assert (folder / f"{stem}.txt").read_bytes() == "茶 🫖".encode()
        assert (folder / f"{stem}.bin").read_bytes() == b"\x00\xff7"


def test_await_keeps_the_objects_returned_by_a_call(folder: Path):
    """Fresh results can be stored and the items of a returned list can be changed."""
    program = """class Result:
    name: str

    @staticmethod
    async def pair() -> list[Result]:
        return [Result("first"), Result("second")]


async def check(name: str) -> Result:
    return Result(name)


async def main():
    groups: dict[str, list[Result]] = {}
    for name in ["home", "help"]:
        result = await check(name)
        groups.setdefault("team", []).append(result)
    print([item.name for item in groups["team"]])
    rows = await Result.pair()
    rows[0].name = "changed"
    print(rows[0].name, rows[1].name)
"""
    expected = "['home', 'help']\nchanged second\n"
    for source in (program, program.replace("async ", "").replace("await ", "")):
        assert run(folder, source) == (0, expected, "")


def test_waits_outside_iterator_closures(folder: Path):
    """Both tests stop at the second item, and sorting computes its direction only once."""
    program = """async def twice(n: int) -> int:
    print(n)
    return n * 2


async def main():
    xs = [1, 2, 3]
    print(any(await twice(x) == 4 for x in xs))
    print(all(x < 2 for x in xs if await twice(x) > 0))
    xs.sort(key=lambda x: await twice(x), reverse=await twice(7) == 14)
    print(xs)
    counts: dict[str, int] = {}
    print(counts.setdefault("a", await twice(4)))
"""
    expected = "1\n2\nTrue\n1\n2\nFalse\n7\n1\n2\n3\n[3, 2, 1]\n4\n8\n"
    assert run(folder, program) == (0, expected, "")


def test_async_main_waits_for_each_call_and_reports_errors(folder: Path):
    """A mutable list remains usable across a wait, including across files."""
    (folder / "prices.crn").write_text(
        "async def twice(n: int) -> int:\n    return n * 2\n", encoding="utf-8"
    )
    program = """from .prices import twice


class Problem(Exception):
    pass


async def fill(mutable rows: list[int], n: int) raise Problem:
    if n < 0:
        raise Problem("negative")
    rows.append(n)
    rows.append(await twice(n))


async def main() raise Problem:
    rows: list[int] = []
    for n in [2, 3]:
        await fill(rows, n) or raise
    print(rows)
    try:
        await fill(rows, -1)
    except Problem as e:
        print(e)
"""
    expected = "[2, 4, 3, 6]\nnegative\n"
    assert run(folder, program) == (0, expected, "")
    assert run(folder, program + "    await fill(rows, -2) or raise\n") == (
        1,
        expected,
        "negative\n",
    )


COUNTER = """
class Counter:
    value: int

    def add(mutable self, n: int = 1) -> int:
        self.value += n
        return self.value

    def clear(mutable self):
        self.value = 0


def start() -> Counter:
    return Counter(10)
"""


def test_a_new_object_can_change_to_give_a_result(folder: Path):
    """Read a changing method's result on a constructor, a factory and a copy."""
    program = "from std.random import Rng\n" + COUNTER + """
def main():
    count = Counter(4)
    print(Counter(3).add(), start().add(2), clone(count).add(), count.value)
    assert Counter(2).add() == 3
    rng = Rng(42)
    print(Rng(42).randint(1, 6) == rng.randint(1, 6))
"""
    assert run(folder, program) == (0, "4 12 5 4\nTrue\n", "")


def test_a_change_still_needs_someone_to_see_it(folder: Path):
    """Discarded changes, mutable arguments and changes through views need a place."""
    program = COUNTER + """
class Box:
    row: list[int]

    def first(self) -> view list[int]:
        return self.row

    def put(mutable self) -> int:
        self.row.append(1)
        return len(self.row)


def grow(mutable xs: list[int]) -> int:
    xs.append(1)
    return len(xs)


def main():
    Counter(1).add()
    start().clear()
    users = [2, 1]
    users[:1].sort()
    box = Box([1])
    box.first().append(3)
    print(grow([1]))
    print(Box(users).put(), users)
"""
    code, _, said = run(folder, program)
    assert code == 1
    # Somebody else may have what a function gives, and sees the change.
    assert said.count("this has no name, so nobody would see the change") == 3, said


def test_list_order_only_checks_floats_up_to_the_first_difference(folder: Path):
    """Only a NaN reached during a comparison prevents sorting."""
    program = """def main():
    nan = float("NaN") or stop
    print(sorted([[2.0, nan], [1.0, 2.0]])[0])
    print(sorted([[1.0, nan], [1.0, 0.0]]))
"""
    code, out, error = run(folder, program)
    assert code != 0 and out == "[1.0, 2.0]\n", error
    assert "main.crn:4: NaN has no order" in error


@pytest.mark.parametrize(
    ("expression", "details"),
    [
        ("f(3) == f(4)", "left = 3, right = 4"),
        ('"te" in ["tea"]', "left = 'te', right = ['tea']"),
        ("3 not in [2, 3]", "left = 3, right = [2, 3]"),
        ("3.5 < 3", "left = 3.5, right = 3.0"),
        ("[1, 2] == [1]", "left = [1, 2], right = [1]"),
        ("False and f(1) == 2", ""),
        ("1 < 0 < f(2)", ""),
    ],
)
def test_assert_shows_the_expression_and_operands(folder: Path, expression: str, details: str):
    """Report the operands without changing their evaluation order or short-circuiting."""
    program = f"""def f(n: int) -> int:
    print(n)
    return n

def main():
    assert {expression}
"""
    code, out, err = run(folder, program)
    assert code == 101, err
    assert out == ("3\n4\n" if expression.startswith("f(") else "")
    expected = f"main.crn:6: assert {expression}\n"
    assert err == expected + (f"  {details}\n" if details else "")


def test_assert_uses_the_original_comparison(folder: Path):
    """Mixed numbers compare exactly and an object's method still decides equality."""
    program = """class Part:
    count: int

    def __eq__(self, other: Part) -> bool:
        return self.count % 2 == other.count % 2

def main():
    large = 9007199254740993
    assert large > 9007199254740992.0
    assert 9007199254740992.0 < large
    assert Part(1) == Part(3)
    assert Part(1) == Part(2)
"""
    code, _, err = run(folder, program)
    assert code == 101, err
    assert err == (
        "main.crn:12: assert Part(1) == Part(2)\n" "  left = Part(count=1), right = Part(count=2)\n"
    )


def test_assert_false_stops_a_branch(folder: Path):
    """An impossible branch needs no return and contributes no None to the next line."""
    program = """def matched(value: int | None) -> int:
    match value:
        case None:
            assert False, "missing {value}"
        case given:
            return given

def guarded(value: int | None) -> int:
    if value is None:
        assert False
    return value

def main():
    print(matched(5), guarded(6))
    print(matched(None))
"""
    expected = (
        "Traceback (most recent call last):\n"
        "  main.crn:15, in main\n"
        "  main.crn:4, in matched\n"
        "main.crn:4: missing {value}\n"
    )
    assert run(folder, program) == (101, "5 6\n", expected)

    possible = program.replace("assert False", "assert value is None")
    code, _, said = run(folder, possible)
    assert code == 1
    assert "`matched` can end without giving int" in said
    assert "this may be None, and here int is needed" in said


def test_a_program_runs_where_it_is_started(folder: Path):
    (folder / "words.txt").write_text("tea cup tea", encoding="utf-8")
    program = """
def main():
    counts: dict[str, int] = {}
    for word in (read_text("words.txt") or stop).split():
        counts[word] = counts.get(word, 0) + 1
    print(counts)

def unused(_a: int) -> int:
    return 1
"""
    assert run(folder, program) == (0, "{'tea': 2, 'cup': 1}\n", "")


def test_print_stops_quietly_when_the_reader_leaves(folder: Path):
    """A reader like `head -1` can close stdout without a traceback."""
    source = folder / "main.crn"
    source.write_text(
        "def main():\n    for i in range(1000000):\n        print(i)\n", encoding="utf-8"
    )
    command = [sys.executable, "-m", "carnelian", "run", str(source)]
    with subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child:
        assert child.stdout.readline().strip() == b"0"
        child.stdout.close()
        assert child.stderr.read() == b""
        assert child.wait() == 0


def test_last_increment_still_checks_overflow(folder: Path, monkeypatch: pytest.MonkeyPatch):
    """An unread final update is valid even with warnings denied, and still runs."""
    monkeypatch.setenv("RUSTFLAGS", "-Dwarnings")
    program = "def main():\n    i = 9223372036854775807\n    i += 1\n"
    assert run(folder, program) == (101, "", "main.crn:3: the result does not fit into int\n")


def test_a_stop_names_the_line_and_nothing_of_rust(folder: Path):
    program = "def main():\n    xs = [1]\n    print(xs[0])\n    print(xs[3])\n"
    said = "main.crn:4: there is no item 3 in a list of 1\n"
    assert run(folder, program) == (101, "1\n", said)


@pytest.mark.parametrize(
    "expression",
    [
        "_ = any([1 // x > 0 for x in [1, 0]])",
        "_ = all([1 // x < 0 for x in [1, 0]])",
        "_ = sorted([0], key=lambda x: 1 // x)[0]",
        "_ = sorted([1, 0], key=lambda x: (x, 1 // x))",
        "_ = min([0], key=lambda x: 1 // x)",
        "_ = max([0], default=1, key=lambda x: 1 // x)",
        "items.sort(key=lambda x: 1 // x)",
        "items.sort(reverse=1 // items[0] > 0)",
        '_ = 10 // 0 in b""',
    ],
)
def test_eager_expressions_stop_on_their_own_line(folder: Path, expression: str):
    """An ignored result still evaluates the list, all key parts and the sort direction."""
    program = f'def main():\n    items = [0]\n    {expression}\n    print("done")\n'
    code, said, why = run(folder, program)
    assert code == 101 and not said and why.endswith("main.crn:3: division by zero\n"), why


def test_membership_borrows_left_and_stops_before_right(folder: Path):
    """`xs[i] in ys` stops at a left item that is not there, before the right side runs."""
    stopping = """
def right() -> list[str]:
    print("right")
    return ["a"]

def main():
    xs = ["a"]
    print(xs[5] in right())
"""
    code, said, why = run(folder, stopping)
    assert code == 101 and not said and "main.crn:8: there is no item 5 in a list of 1" in why, (
        code,
        said,
        why,
    )


def test_membership_copies_nothing(folder: Path):
    """`in` and comparisons only look at items of a list."""
    borrowing = """
def right() -> list[str]:
    print("right")
    return ["a"]

def check(xs: list[str], ys: list[str], zs: list[str], seen: dict[str, int]) -> bool:
    return (
        xs[0] in ys
        and xs[0] not in seen
        and xs[0] in right()
        and xs[0] == ys[0] == zs[0]
        and xs[0] < ys[0] < zs[0]
    )
"""
    source = folder / "borrow.crn"
    source.write_text(borrowing, encoding="utf-8")
    explained = subprocess.run(
        [sys.executable, "-m", "carnelian", "explain", str(source)],
        cwd=folder,
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    assert explained.returncode == 0, explained.stderr
    assert "nothing is copied" in explained.stdout, explained.stdout


def test_unpack_checks_the_list_before_assignment(folder: Path):
    """A list must hold exactly as many values as there are names."""
    program = 'def main():\n    key, value = "a=b=c".split("=")\n    print(key, value)\n'
    assert run(folder, program) == (101, "", "main.crn:2: there are 3 items for 2 names\n")


def test_a_program_that_is_built_to_be_fast_stops_at_the_same_places(folder: Path):
    program = """
def main():
    largest = 9_223_372_036_854_775_807
    print(optimized())
    print(largest + 1)

def optimized() -> bool:
    rust:
        !cfg!(debug_assertions)
"""
    said = "main.crn:5: the result does not fit into int"
    assert run(folder, program)[1] == "False\n"
    code, wrote, why = run(folder, program, "", "--release")
    assert (code, wrote) == (101, "True\n") and said in why


def test_run_skips_only_one_initial_separator(folder: Path):
    """Program flags and later separators pass through unchanged."""
    program = "from std.env import args\n\n\ndef main():\n    print(args())\n"
    (folder / "main.crn").write_text(program, encoding="utf-8")
    command = [sys.executable, "-m", "carnelian", "run", "main.crn"]
    for args in [["--flag", "--"], ["--", "--flag", "--"], ["--", "--", "--flag"]]:
        text = subprocess.check_output(command + args, cwd=folder, encoding="utf-8")
        assert text.strip() == str(args[-2:])


def test_an_item_cannot_change_the_list_being_printed(folder: Path):
    """A callback while writing a list cannot append to that same list."""
    program = """class Note:
    act: () -> int

    def __repr__(self) -> str:
        self.act()
        return "note"


def quiet() -> int:
    return 0


def main():
    log: list[Note] = []

    def grow() -> int:
        if len(log) < 2:
            log.append(Note(quiet))
        return 0

    log.append(Note(grow))
    print(log)
"""
    code, output, error = run(folder, program)
    assert (code, output) == (101, "")
    assert "main.crn:22" in error and "being printed" in error, error
    assert "RefCell" not in error


def test_a_multi_frame_stop_shows_a_traceback(folder: Path):
    """Multi-frame stops list Carnelian callers outermost-first and fold deep recursion."""
    program = """class Shop:
    @staticmethod
    def pick(xs: list[int]) -> int:
        return xs[3]

    def charge(self, xs: list[int]) -> int:
        return Shop.pick(xs) + 1

def main():
    print(Shop().charge([1]))
"""
    expected = (
        "Traceback (most recent call last):\n"
        "  main.crn:10, in main\n"
        "  main.crn:7, in Shop.charge\n"
        "  main.crn:4, in Shop.pick\n"
        "main.crn:4: there is no item 3 in a list of 1\n"
    )
    assert run(folder, program) == (101, "", expected)

    recursive = """def countdown(n: int) -> int:
    if n == 0:
        assert False, "zero"
    return countdown(n - 1) + 1

def main():
    print(countdown(6))
"""
    code, _, err = run(folder, recursive)
    assert code == 101
    assert err == (
        "Traceback (most recent call last):\n"
        "  main.crn:7, in main\n"
        "  main.crn:4, in countdown\n"
        "  main.crn:4, in countdown\n"
        "  main.crn:4, in countdown\n"
        "  [Previous line repeated 3 more times]\n"
        "  main.crn:3, in countdown\n"
        "main.crn:3: zero\n"
    )

    _, _, err = run(folder, recursive.replace("countdown(6)", "countdown(4)"))
    assert "\n  [Previous line repeated 1 more time]\n" in err


def test_a_change_of_what_is_lent_stops_with_its_line(folder: Path):
    """A name hides from the compiler that both arguments lead to one list."""
    program = """class Team:
    rows: list[int]

def grow(rows: view list[int], mutable team: Team):
    team.rows.append(1)
    print(len(rows))

def main():
    team = Team([1])
    kept = team.rows
    grow(kept, team)
"""
    code, _, err = run(folder, program)
    assert code == 101
    assert "  main.crn:11, in main\n" in err
    assert err.endswith("main.crn:5: something still looks at this, and it cannot change\n")


def test_a_copied_key_is_whole_or_stops(folder: Path):
    """A hash reads what leads back to the object. `copy.deepcopy` fails for both programs."""
    program = """class Key:
    name: str
    next: Key | None = None
    inside: set[Key] = set()

    def __eq__(self, other: Key) -> bool:
        return self.name == other.name

    def __hash__(self) -> int:
        next = self.next
        return hash((self.name, "" if next is None else next.name, HOW))

def main():
    a = Key("a")
    b = Key("b", a)
    a.next = b
    a.inside.add(Key("x"))
    b.inside.add(Key("y"))
    a.inside.add(b)
    b.inside.add(a)
    c = clone(a)
    print([(one.name, one in c.inside, c in one.inside) for one in c.inside])
"""
    code, out, err = run(folder, program.replace("HOW", "0"))
    assert (code, out) == (0, "[('x', True, False), ('b', True, True)]\n"), err

    code, out, err = run(folder, program.replace("HOW", "len(self.inside) > 0"))
    assert (code, out) == (101, "")
    assert "  main.crn:21, in main\n" in err
    assert err.endswith("main.crn:11: this is still changing, and cannot be looked at\n")


def test_a_closure_is_the_same_frame_as_its_function(folder: Path):
    """What a list or a test is made with is no caller, and each call of a function is still one."""
    program = """def deep(n: int) -> list[int]:
    return [6 // n if n < 1 else deep(n - 1)[0] for _ in range(1)]

def spread(xs: list[int]) -> bool:
    return any(deep(x)[0] > 1 for x in xs)

def main():
    print(
        spread([1])
    )
"""
    code, _, err = run(folder, program)
    line = 9  # The line of the call.
    assert code == 101
    assert err == (
        "Traceback (most recent call last):\n"
        f"  main.crn:{line}, in main\n"
        "  main.crn:5, in spread\n"
        "  main.crn:2, in deep\n"
        "  main.crn:2, in deep\n"
        "main.crn:2: division by zero\n"
    )


def test_a_traceback_has_the_line_inside_a_value(folder: Path):
    """The line that calls, once for each call, and also where a function in a name is called."""
    program = """def half(size: int, parts: int) -> int:
    return size // parts

def chosen(size: int, is_whole: bool) -> int:
    if is_whole:
        found = size
    else:
        parts = size - 3
        found = half(size, parts)
    return found

def shares(sizes: list[int]) -> list[int]:
    made: list[int] = []
    for size in sizes:
        parts = size - 3
        made.append(half(size, parts) + 1)
    return made

def later(size: int) -> int:
    each = lambda parts: half(size, parts)
    size_again = size + 1
    return each(0) + size_again

def main():
    print(CALL)
"""
    for call, between in [
        ("chosen(3, False)", ["9, in chosen"]),
        ("shares([5, 3])", ["16, in shares"]),
        ("later(3)", ["22, in later", "20, in later"]),
    ]:
        code, _, err = run(folder, program.replace("CALL", call))
        frames = ["25, in main", *between, "2, in half"]
        assert code == 101
        assert err == (
            "Traceback (most recent call last):\n"
            + "".join(f"  main.crn:{frame}\n" for frame in frames)
            + "main.crn:2: division by zero\n"
        )


def test_an_error_that_comes_out_is_said_with_its_cause(folder: Path):
    program = """
class NoNumber(Exception):
    pass

def main() raise NoNumber:
    print(int("x") or raise NoNumber("this is no number"))
"""
    assert run(folder, program) == (1, "", 'this is no number: "x" is no int\n')


def test_the_rust_in_a_file_is_laid_out_as_the_project_wants(folder: Path):
    """`-o` asks rustfmt, which reads the settings near the file. Without one the text stays."""
    call = "add(first, second, first + second, first * second, first - second, second - first)"
    params = ", ".join(f"another_number_{at}: int" for at in "abcdef")
    program = f"""def add({params}) -> int:
    return another_number_a + another_number_b

def total(first: int, second: int) -> int:
    return {call} + {call}
"""
    (folder / "main.crn").write_text(program, encoding="utf-8")
    command = [sys.executable, "-m", "carnelian", "build", "main.crn"]
    shown = subprocess.check_output(command, cwd=folder, encoding="utf-8")

    def written(**env: str) -> str:
        subprocess.run([*command, "-o", "main.rs"], cwd=folder, env=os.environ | env, check=True)
        return (folder / "main.rs").read_text(encoding="utf-8")

    laid_out = written()
    assert max(map(len, shown.splitlines())) > 140
    assert max(map(len, laid_out.partition("mod crn")[0].splitlines())) <= 100
    assert "".join(laid_out.split()).startswith("".join(shown.split())[:60])

    (folder / "rustfmt.toml").write_text("tab_spaces = 2\n", encoding="utf-8")
    assert "\n  another_number_a: i64," in written()
    assert written(PATH="") == shown


def test_a_file_without_main_is_not_run(folder: Path):
    said = "carnelian: main.crn has no `def main():` to run\n"
    assert run(folder, "def other():\n    pass\n") == (2, "", said)
    assert run(folder, "def main(n: int):\n    pass\n") == (2, "", said)


def test_a_wrong_program_is_not_run(folder: Path):
    code, out, err = run(folder, "def main():\n    print(x)\n")
    assert (code, out) == (1, "")
    assert "main.crn:2:11" in err


def test_rust_in_a_program_is_wrong_at_its_line(folder: Path):
    program = """
def half(n: int) -> int:
    rust:
        let two = 2;

        n / tow

def main():
    print(half(4))
"""
    code, out, err = run(folder, program)
    assert (code, out) == (1, "")
    assert "main.crn:6:13: rust: cannot find value `tow` in this scope" in err
    assert "6 |         n / tow\n  |             ^^^" in err


def test_a_deeper_line_of_rust_has_its_column(folder: Path):
    program = """def main():
    rust:
        if true {
            let _ = "早"; nope();
        }
"""
    code, _, err = run(folder, program)
    assert code == 1
    assert "main.crn:4:26: rust: cannot find function `nope`" in err


def test_none_for_a_generic_parameter(folder: Path):
    """Pass an absent or present value to the same generic function."""
    program = """
def show[T: Shown](value: T | None) -> str:
    if value is None:
        return "none"
    return str(value)

def main():
    print(show[int](None), show[str](None), show[int](7), show[str]("tea"))
"""
    assert run(folder, program) == (0, "none none 7 tea\n", "")

    required = "def need[T](value: T) -> T:\n    return value\n"
    code, _, said = run(folder, required + "\ndef main():\n    print(need[int](None))\n")
    assert code == 1 and "`value` is int, and this is None" in said


def test_generic_parameter_can_stand_for_an_optional_type(folder: Path):
    """Lends the whole option to a plain T and the inside only to T | None."""
    program = """
def show[T: Shown](value: T) -> str:
    return str(value)

def same[T](value: T) -> T:
    return value

def each[T: Shown](values: list[T]) -> list[str]:
    return [str(one) for one in values]

def report(n: int | None, text: str | None):
    print(show(n), show(text), same(n), same(text))

def main():
    report(7, "tea")
    report(None, None)
    numbers: list[int | None] = [7, None]
    print(each(numbers), same(numbers))
    labels: list[str | None] = ["tea", None]
    print(each(labels), show(labels))
"""
    code, said, why = run(folder, program)
    assert (code, said) == (
        0,
        "7 tea 7 tea\nNone None None None\n"
        "['7', 'None'] [7, None]\n['tea', 'None'] ['tea', None]\n",
    ), why

    wrong = program.replace("each(numbers)", "each[int](numbers)")
    code, _, why = run(folder, wrong)
    assert code == 1 and "list[int]" in why and "list[int | None]" in why, why


def test_a_file_alone_uses_the_newest_crate(folder: Path):
    program = """
from rust.regex import Regex

def main():
    word = Regex("[a-z]+") or stop
    print([found.as_str() for found in word.find_iter("tea, 2 cups")])
    print(Regex("(") or stop)
"""
    wrong = program.replace('print(Regex("(") or stop)', 'word = Regex("(") or stop')
    code, out, err = run(folder, wrong)
    assert (code, out) == (101, "['tea', 'cups']\n")
    assert err.startswith("main.crn:7: regex parse error:")


def test_a_dict_is_emptied_from_the_front(folder: Path):
    """Where the others move each time, this takes half a minute."""
    program = """
def main():
    left = {f"job {n}": n for n in range(100_000)}
    total = 0
    for name in list(left):
        total += left.pop(name)
    print(total, len(left), {3, 1, 3} - {1})
"""
    began = time.perf_counter()
    assert run(folder, program)[:2] == (0, "4999950000 0 {3}\n")
    assert time.perf_counter() - began < 25


def test_key_functions_codegen_stdlib_and_stops(folder: Path):
    """Functions and methods work in key= and std.seq without Arc, preserving stop lines."""
    direct = """
class Talk:
    name: str
    start: int

    def size(self) -> int:
        return self.start

def begins(talk: Talk) -> int:
    return talk.start

def main():
    talks = [Talk("b", 2), Talk("a", 1)]
    talks.sort(key=begins)
    talks.sort(key=Talk.size)
    print(talks[0].name)
"""
    source = folder / "direct.crn"
    source.write_text(direct, encoding="utf-8")
    out = folder / "direct.rs"
    built = subprocess.run(
        [sys.executable, "-m", "carnelian", "build", str(source), "-o", str(out)],
        cwd=folder,
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    assert built.returncode == 0, built.stderr
    rust = out.read_text(encoding="utf-8")
    assert "Arc<" not in rust

    program = """
from std.seq import grouped, partition, count_where

class Talk:
    name: str
    start: int

    def size(self) -> int:
        return self.start

def begins(talk: Talk) -> int:
    return talk.start

def sort_with[T](xs: list[T], key_fn: (T) -> int) -> list[T]:
    return sorted(xs, key=key_fn)

def make_key() -> (int) -> int:
    print("make_key")
    return lambda n: -n

def main():
    talks = [Talk("b", 2), Talk("a", 1), Talk("c", 2)]
    print([t.name for t in sort_with(talks, begins)], sort_with(["bb", "a"], len))
    print(grouped(["bb", "a", "cc"], key=len), grouped(key=len, items=["bb", "a"]))
    print(grouped(["B", "a", "b"], key=str.lower))
    print(grouped(talks, key=Talk.size), grouped([-3, 2, 3], key=abs))
    print(partition(["a", "1", "b", "2"], str.isdigit), count_where(["A", "b", "C"], str.isupper))
    how = lambda n: n % 2
    print(grouped([1, 2, 3, 4], key=how))
    empty: list[int] = []
    print(sorted([1, 2, 3], key=make_key()), sorted(empty, key=make_key()))
"""
    expected = (
        "['a', 'b', 'c'] ['a', 'bb']\n"
        "{2: ['bb', 'cc'], 1: ['a']} {2: ['bb'], 1: ['a']}\n"
        "{'b': ['B', 'b'], 'a': ['a']}\n"
        "{2: [Talk(name='b', start=2), Talk(name='c', start=2)], 1: [Talk(name='a', start=1)]} "
        "{3: [-3, 3], 2: [2]}\n"
        "(['1', '2'], ['a', 'b']) 2\n"
        "{1: [1, 3], 0: [2, 4]}\n"
        "make_key\nmake_key\n"
        "[3, 2, 1] []\n"
    )
    assert run(folder, program) == (0, expected, "")

    overflow = """
def main():
    print(sorted([-9223372036854775808], key=abs))
"""
    code, _, err = run(folder, overflow)
    assert code == 101 and "main.crn:3:" in err, err

    divzero = """
def inv(n: int) -> int:
    return 10 // n

def main():
    print(min([0], key=inv))
"""
    code, _, err = run(folder, divzero)
    assert code == 101 and "main.crn:3:" in err and "division by zero" in err, err


def test_key_functions_refuse_invalid_callables(folder: Path):
    """Failing, mutating, async, wrong-type, or aliasing callables are refused as keys."""
    program = """
from std.seq import grouped

class Talk:
    name: str
    start: int

    def size(self) -> int:
        return self.start

    def bump(mutable self) -> int:
        self.start += 1
        return self.start

    def parse(self) -> int raise ParseError:
        return int(self.name) or raise

    async def later(self) -> int:
        return self.start

def bad_raise(x: str) -> int raise ParseError:
    return int(x) or raise

def bad_mut(mutable t: Talk) -> int:
    t.start += 1
    return t.start

async def bad_async(t: Talk) -> int:
    return t.start

def two(a: int, b: int) -> int:
    return a + b

async def main() raise ParseError:
    talks = [Talk("1", 1)]
    print(sorted(["2", "1"], key=int))
    print(sorted(["2", "1"], key=int) or raise)
    print(sorted(["2", "1"], key=bad_raise) or raise)
    print(sorted([b"a"], key=bytes.decode) or raise)
    print(sorted(talks, key=Talk.parse))
    print(sorted(talks, key=Talk.bump))
    print(sorted(talks, key=bad_mut))
    print(sorted([[1], [2]], key=list.pop))
    print(sorted(talks, key=bad_async))
    print(sorted(talks, key=Talk.later))
    print(sorted([1, 2], key=str.lower))
    print(sorted([1, 2], key=Talk.size))
    print(sorted([1, 2], key=lambda a, b: a + b))
    print(sorted([1, 2], key=two))
    print(sorted([1, 2], key=3))
    xs = [1, 2]
    how = lambda n: n + len(xs)
    xs.sort(key=how)
    print(grouped(["2", "1"], key=int))
    print(grouped(talks, key=Talk.bump))
"""
    source = folder / "bad_keys.crn"
    source.write_text(program, encoding="utf-8")
    checked = subprocess.run(
        [sys.executable, "-m", "carnelian", "check", str(source)],
        cwd=folder,
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    code, err = checked.returncode, checked.stderr
    assert code == 1
    for expected in (
        "`int` may fail, and cannot be used as a `key`",
        "`bad_raise` may fail, and cannot be used as a `key`",
        "`bytes.decode` may fail, and cannot be used as a `key`",
        "`Talk.parse` may fail, and cannot be used as a `key`",
        "`Talk.bump` changes what it is given, and a `key` only looks at the items",
        "`bad_mut` changes what it is given, and a `key` only looks at the items",
        "`list.pop` changes what it is given, and a `key` only looks at the items",
        "`bad_async` is async and cannot be used as a `key`",
        "`Talk.later` is async and cannot be used as a `key`",
        "`str.lower` takes str, and the items are int",
        "`Talk.size` takes Talk, and the items are int",
        "a `key` takes one item",
        "`two` also needs `b`",
        "a `key` is a function for one item, and this is int",
        "`int` may fail, and cannot be used as a callback",
        "`Talk.bump` changes what it is given, and such a function cannot",
    ):
        assert expected in err, (expected, err)


def test_a_list_is_empty_while_its_keys_are_worked_out(folder: Path):
    """As in Python, whatever name the key sees the list by, and nobody may add to it."""
    program = """class Row:
    all: list[int]

    def ordered(mutable self, key: (int) -> int):
        self.all.sort(key=key)

    def size(self) -> int:
        return len(self.all)


def main():
    xs = [3, 1, 2]
    other = xs
    seen: list[int] = []

    def key(one: int) -> int:
        seen.append(len(other))
        return one if len(other) == 0 else -one

    xs.sort(key=key, reverse=True)
    print(xs, other, seen)

    row = Row([2, 3, 1])
    row.ordered(lambda one: one + 10 * row.size())
    print(row.all)

    def grows(one: int) -> int:
        other.append(one)
        return one

    xs.sort(key=grows)
"""
    code, said, error = run(folder, program)
    assert (code, said) == (101, "[3, 2, 1] [3, 2, 1] [0, 0, 0]\n[1, 2, 3]\n"), error
    assert "main.crn:31: the list changed while it was being sorted" in error


def test_a_name_of_rust_that_nobody_uses(folder: Path):
    program = """def used(fn: int, n: int) -> int:
    n = 5
    return n


def main():
    box = 1
    impl = [2]
    keep = lambda type: 3
    print(used(1, 2), keep(1))
"""
    assert run(folder, program) == (0, "5 3\n", "")


def test_things_right_inside_of_a_list_are_sorted_by_a_key(folder: Path):
    program = """class Player:
    hp: int


class Team:
    players: list[own Player]

    def order(mutable self):
        self.players.sort(key=lambda p: p.hp)


def main():
    team = Team([Player(3), Player(1), Player(2)])
    team.order()
    print([p.hp for p in team.players])
    team.players.sort(key=lambda p: p.hp, reverse=True)
    team.players[0].hp += 1
    print(team.players)
"""
    said = "[1, 2, 3]\n[Player(hp=4), Player(hp=2), Player(hp=1)]\n"
    assert run(folder, program) == (0, said, "")


def test_a_field_with_a_union_of_bigint_is_shown(folder: Path):
    program = """class Tag:
    name: str


class Shelf:
    label: int | bigint | Tag

    def says(self) -> str:
        return f"{self.label}"


def main():
    big = Shelf(bigint(2) ** 70)
    print(Shelf(3).says(), big.says(), Shelf(Tag("b")).says())
    print(big == Shelf(bigint(2) ** 70), Shelf(Tag("a")) == Shelf(Tag("a")), big == Shelf(1))
"""
    said = "3 1180591620717411303424 Tag(name='b')\nTrue True False\n"
    assert run(folder, program) == (0, said, "")
