# Rust crates

## Rust's standard library

`rust.std` gives access to Rust's standard library without a dependency in `Cargo.toml`.

```python
from rust.std.time import Instant


def elapsed_sum(numbers: view list[int]) -> tuple[int, float]:
    start = Instant.now()
    result = sum(numbers)
    return result, start.elapsed().as_secs_f64()
```

Rust's `Instant::now()` becomes `Instant.now()`. For the Carnelian standard library, use `from std.time import Instant`
and `Instant()` instead. See [std.time](../library/time.md#stdtime).

Rust atomics can change through an ordinary reference. If a function calls `fetch_add`, `swap`
or `store` on a caller's counter, write `mutable counter: Arc[AtomicI64]`. Calling `load` only
reads it. Cloning an `Arc` gives another handle to the same counter, not an independent counter.
In `together`, one line cannot update a counter that another line reads or updates. See the
[ticket server](../../tests/projects/tickets/main.crn) for a `mutable` request state.

## Use a crate

```python
from rust.regex import Error as RegexError, Regex


def numbers(text: str) -> own list[int] raise RegexError, ParseError:
    number = Regex("[0-9]+") or raise
    return [int(found.as_str()) or raise for found in number.find_iter(text)]
```

In a project, run `cargo add regex` first. The compiler reads signatures from the version Cargo selects.
A standalone file uses the latest version. To import from a submodule, write `from rust.regex.bytes import Regex as BytesRegex`.

Some items require a Cargo feature. For `reqwest::blocking::Client` and `response.json[Order]()`,
run `cargo add reqwest --features blocking,json`.

| Rust API | Carnelian call or value |
|---|---|
| `Regex::new(text)` | `Regex(text)` |
| `Type::function(x)` | `Type.function(x)` |
| `Shutdown::Both` | `Shutdown.Both` |
| `value.method(x)` | `value.method(x)`; import extension traits for methods supplied by a blanket implementation |
| `Result<T, E>` | a `T` or an error to handle with `fallback`, `or raise`, `or stop` or `try` |
| `Option<T>` | `T \| None`; check for `None` explicitly |
| iterator | `for`, a comprehension or `list(...)` |
| `usize`, `u8`, `i32` and other integer widths | an `int`, checked when crossing the boundary |
| `&str`, `String` | `str` |
| `&[u8]`, `Vec<u8>`, `[u8; N]`, `&[u8; N]` | `bytes`; fixed lengths are checked at the literal or at the call |
| `bytes::Bytes`, `Cow<[u8]>` results | `bytes`, including `body = await reply.bytes() or stop` |
| `&[T]`, `Vec<T>` for other element types | `list[T]` |

Use a result marked `#[must_use]` even after `or raise` or `or stop`. Give a resource a name to
keep it alive. To discard a result immediately, write `_ = ...` and leave `_` unread.

A public Rust unit struct is also a value. With `from rust.chrono import TimeZone, Utc`, use
`Utc.now()` for the associated function, `Utc.timestamp_opt(5, 0)` for a trait method, and
`date.with_timezone(Utc)` to pass the value. `Utc` needs no parentheses.

A Rust alias such as `chrono.Duration` names the same type as `chrono.TimeDelta`. You can also
import aliases that pass their type parameters straight through in order. With a crate value,
`+`, `-`, `*`, `/`, `%` and unary `-` use the corresponding Rust implementations. For example,
`day + Duration.days(7)` gives a date and `later - day` gives a duration. Use `/`, not `//`:
`(Wrapping(13) / Wrapping(4))[0]` is `3`, while `13 / 4` is `3.25`.

A Rust tuple struct with all fields public uses positional arguments: `reply = Json("tea")`.
Read `reply[0]` or match it with `case Json(value):`. The same rule applies to `State` from
`rust.axum.extract`, `Wrapping` from `rust.std.num`, and `Reverse` from `rust.std.cmp`.
A crate type implementing `Ord` works in `min`, `max`, `sort`, `sorted` and as a key.
For example, `sorted([3, 9], key=lambda n: Reverse(n))` gives `[9, 3]`. `PartialOrd` alone
allows comparison but not sorting.

A function that Rust declares with `-> !`, such as `exit` from `rust.std.process`, never comes back. A branch that
ends with a call of it leaves, as with `return`.

An omitted trailing type parameter takes its Rust default. For example, `Router()` from `rust.axum`
uses `Router`'s default state type `()`. A default can also refer to an earlier type parameter.

Use a crate's enum variants as values, arguments or patterns. For example, `SeekFrom.End(-4)`
constructs a variant and `case SeekFrom.End(offset):` reads its field. For a Rust enum marked
`#[non_exhaustive]`, add `case _:` even if you listed every variant you know. Comparison requires
Rust's `PartialEq` implementation.

A single imported error in `except UrlError as problem:` binds the original error. You can
`match problem:` with `case UrlError.InvalidIpv6Address:`. `print(problem)` displays the message;
use `str(problem)` to store it as text.

A `regex::Match` refers to the searched text. Keep that text in scope while using the match. `found.as_str()`
gives text you can return or store. Rust's `found.start()` counts UTF-8 bytes; Carnelian string indexes count
characters. For matches with character offsets, use [std.regex](../library/text.md#stdregex).

Read a value that implements Rust's `Index` with `object[key]`. For example, inside
`for hit in mark.captures_iter(text):`, `hit[1]` gives the first capture and `hit["name"]`
gives the capture named `name`. Use `hit.get(1)` if that capture might be absent.

Indexing reads the object once, then the key once, just like a method taking `&self`.
The object need not be copyable. If computing the key changes the object you borrowed,
compute the key before taking the borrow. You cannot assign to an indexed Rust value.

Use `for id in group.get_args():` for an `impl Iterator` result. A value implementing
`IntoIterator` also works directly in a loop. For fallible items, `for entry in WalkDir(".") or stop:`
checks each result before the loop body. `for row in reader.records() or raise:` reads one CSV
record at a time and passes the first error to the caller.

Use `from rust.rand import RngExt, rng` (`Rng` instead of `RngExt` in rand 0.9). Set `generator = rng()`
and roll a die with `generator.random_range(range(1, 7))`.
For a Rust range parameter, `range(end)` starts at zero and `range(start, end)`
excludes `end`. A third argument would set a step, which Rust ranges do not take. A range does not
become a general-purpose value.

Import `AsyncWriteExt` from `rust.tokio.io` to use `await stream.write_all(data) or raise`.
The future can be awaited without naming its type. To read into a buffer, import `BytesMut` from `rust.bytes`:
with `buffer = BytesMut.zeroed(1024)`, `count = await stream.read(buffer) or raise` fills it. A `bytes` value never
changes and cannot be one. For synchronous file input, import `BufReader`
and `BufRead` from `rust.std.io`. Read one line at a time with `for line in BufReader(file).lines() or stop:`.

## Five standalone examples

Save any one block as `demo.crn` in an empty directory and run `carnelian run demo.crn`.

#### Read JSON with serde_json

`Value` lets you inspect a document without declaring a class. This prints `tea` and `milk`.

```python
from rust.serde_json import Value, from_str


def main():
    document = from_str[Value]('[{"name":"tea"},{"name":"milk"}]') or stop
    items = document.as_array()
    if items is not None:
        for item in items:
            name = item.get("name")
            assert name is not None
            text = name.as_str()
            assert text is not None
            print(text)
```

#### Fetch JSON with reqwest

Check the HTTP status before decoding the body. The default endpoint returns your public IP
address. To use another endpoint returning `{"origin":"..."}`, pass its URL after `demo.crn`.

```python
from rust.reqwest import Client
from std.env import args


async def main():
    urls = args()
    url = urls[0] if urls else "https://httpbin.org/ip"
    client = Client()
    reply = await client.get(url).header("Accept", "application/json").send() or stop
    checked = reply.error_for_status() or stop
    data = await checked.json[dict[str, str]]() or stop
    print(data["origin"])
```

#### Read a file line by line with Tokio

This prints the two import lines of `demo.crn` itself. `None` means the end of the file;
an empty line is still a string.

```python
from rust.tokio.fs import File
from rust.tokio.io import AsyncBufReadExt, BufReader


async def main():
    file = await File.open("demo.crn") or stop
    reader = BufReader(file)
    lines = reader.lines()
    while True:
        line = await lines.next_line() or stop
        if line is None:
            break
        if line.startswith("from "):
            print(line)
```

#### Add days with chrono

```python
from rust.chrono import Duration, NaiveDate


def main():
    start = NaiveDate.from_ymd_opt(2026, 12, 28)
    assert start is not None
    due = start + Duration.days(7)
    print(due.format("%Y-%m-%d").to_string())  # 2027-01-04
```

#### Read a CSV column by name

`Cursor` lets the CSV reader use bytes in memory. For a file, start with
`reader = Reader.from_path("orders.csv") or stop` instead.

```python
from rust.csv import Reader
from rust.std.io import Cursor


def main():
    data = b"item,qty\ntea,3\nmilk,2\n"
    reader = Reader.from_reader(Cursor(data))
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
    print(total)  # 5
```

## The same result for lists

For finite lists of integers, these give the same values without a Rust import. Take `flatten`
and `interleave` from [std.seq](../library/text.md#stdseq).

| Rust | Carnelian |
|---|---|
| `itertools::concat(groups)` | `flatten(groups)` |
| `itertools::interleave(a, b).collect::<Vec<_>>()` | `interleave(a, b)` |
| `itertools::equal(a, b)` | `a == b` |

## Methods that change a value

```python
from rust.std.process import Command


def status(folder: str) -> bool raise IoError:
    git = Command("git")
    git.arg("status").current_dir(folder)
    done = git.status() or raise
    return done.success()
```

`arg` and `current_dir` return a mutable reference to the command. Chain calls on the same line, then use the
original name `git`. Public fields such as `output.stdout` are readable. For a type with parameters, write
`HashMap[str, int]`.

## Files and other resources

```python
from rust.std.fs import File
from rust.std.io import BufReader, BufWriter


def copied(source: str, target: str) raise IoError:
    out = BufWriter(File.create(target) or raise)
    for line in BufReader(File.open(source) or raise).lines() or raise:
        out.write_all(line.encode()) or raise
        out.write_all(b"\n") or raise
    out.flush() or raise
```

The `or raise` after `lines()` handles errors from individual items. `std::io::Error` is `IoError`.
[open](../language/errors.md#files) accepts a `str` or `PathBuf` and returns a `BufReader[File]` or `BufWriter[File]`.

A Rust call can take the original value. Start with an ordinary parameter:

```python
from rust.std.fs import File
from rust.std.io import BufWriter


def write_line(file: File, line: str) raise IoError:
    out = BufWriter(file)
    out.write_all(line.encode()) or raise
    out.flush() or raise


def save(path: str) raise IoError:
    file = File.create(path) or raise
    write_line(file, "done\n") or raise
```

`BufWriter` takes the file, so `write_line` needs the original too. Give it a fresh file or one that nobody
else holds and that you won't use again. This also applies to methods that take their receiver by value.
Carnelian won't silently call a crate's `clone` method to keep a second copy. To guarantee that a parameter
always takes the original, even when the function only reads it, write `file: own File`.

Use `with (File.create(path) or raise) as file:` to close a file at the end of a block. The block still needs
the file to close it, so don't give it away. The same applies to connections and locks.

## Types that a call chooses

```python
from rust.rusqlite import Connection, Error as SqlError
from rust.rusqlite.types import FromSql


implement Connection:
    def scalar[T: FromSql](self, sql: str) -> T raise SqlError:
        return self.query_row(sql, (), lambda row: row.get(0) or raise) or raise


def people(db: view Connection) -> int raise SqlError:
    return db.scalar[int]("SELECT COUNT(*) FROM people") or raise
```

`[T: FromSql]` requires the crate's `FromSql` trait. `scalar[int]` selects the result type. The `or raise` inside
the lambda returns an error to `query_row`, which passes it back to the caller.

## Implement a Rust trait

Give a class or enum the methods a crate asks for. Here `csv` writes to a byte counter instead of a file:

```python
from rust.csv import Writer
from rust.std.io import Write


class Counter:
    count: int = 0


implement Write for Counter:
    def write(mutable self, buf: bytes) -> usize raise IoError:
        self.count += len(buf)
        return usize(len(buf))

    def flush(mutable self) raise IoError:
        pass


def main():
    writer = Writer.from_writer(Counter())
    writer.write_record([b"2", b"Milk, hot"]) or stop
    saved = writer.into_inner() or stop
    print(saved.count)  # 14, including quotes and the newline
```

You can also write `class Counter(Write):` and put both methods in the class. `Write` supplies `write_all`.
If you leave out a required method, the compiler gives you its `def` line.

## Derive a trait

Use the crate's derive macro to read arguments with `clap` or exchange JSON with `serde_json`:

```python
from rust.clap import Parser
from rust.serde import Serialize
from rust.serde_json import to_string


@derive(Parser, Serialize)
class Args:
    item: str
    count: int


def main():
    args = Args.parse()
    print(to_string(args) or stop)
```

In a Cargo project, enable `derive` on `clap` and `serde`. Pass `tea 3` to print `{"item":"tea","count":3}`.
To read a value, derive `Deserialize` and call `from_str[Order](text) or stop`.

## Callbacks a crate keeps

A crate can call a function after the code that made it returns. Here each worker gets its name when it starts:

```python
from rust.tokio.runtime import Builder


def name_workers(mutable builder: view Builder, prefix: str):
    builder.thread_name_fn(lambda: prefix + "-io")
```

The callback keeps `prefix`. The crate may call it on another thread, so it cannot use a list, a dict, a set or an
object: these belong to one thread. Take a number or a text out of them first.

---

[For Rust: all pages](README.md)
