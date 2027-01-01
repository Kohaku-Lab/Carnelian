# For Rust

To call Rust from a `.crn` file, import an existing function or type. To call Carnelian from Rust,
[add a module to a Cargo project](#in-a-cargo-project). The [type table](#types-at-the-boundary) shows the signatures
Rust receives.

## Rust crates

### What Rust brings along

`rust.std` gives access to Rust's standard library without a dependency in `Cargo.toml`.

```python
from rust.std.time import Instant


def elapsed_sum(numbers: view list[int]) -> tuple[int, float]:
    start = Instant.now()
    result = sum(numbers)
    return result, start.elapsed().as_secs_f64()
```

Rust's `Instant::now()` becomes `Instant.now()`. For the Carnelian standard library, use `from std.time import Instant`
and `Instant()` instead. See [std.time](../library/README.md#stdtime).

### Use a crate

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
| `Result<T, E>` | a `T` or an error to handle with `or raise`, `or stop` or `try` |
| `Option<T>` | `T \| None` |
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
characters. For matches with character offsets, use [std.regex](../library/README.md#stdregex).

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

### Five standalone examples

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
            name = item.get("name") or stop
            print(name.as_str() or stop)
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
    start = NaiveDate.from_ymd_opt(2026, 12, 28) or stop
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
        total += int(row.get(column) or stop) or stop
    print(total)  # 5
```

### The same result for lists

For finite lists of integers, these give the same values without a Rust import. Take `flatten`
and `interleave` from [std.seq](../library/README.md#stdseq).

| Rust | Carnelian |
|---|---|
| `itertools::concat(groups)` | `flatten(groups)` |
| `itertools::interleave(a, b).collect::<Vec<_>>()` | `interleave(a, b)` |
| `itertools::equal(a, b)` | `a == b` |

### Values that change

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

### Files and other resources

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
[open](README.md#files) accepts a `str` or `PathBuf` and returns a `BufReader[File]` or `BufWriter[File]`.

Passing a `File` to `BufWriter` transfers ownership. A function can accept it as `file: own File`. Use
`with (File.create(path) or raise) as file:` to close the file at the end of a block. The same works for other
non-copyable resources such as connections and locks.

### Types that a call chooses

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

### Implement a Rust trait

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

### Derive a trait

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

### Callbacks a crate keeps

A crate can call a function after the code that made it returns. Here each worker gets its name when it starts:

```python
from rust.tokio.runtime import Builder


def name_workers(mutable builder: view Builder, prefix: str):
    builder.thread_name_fn(lambda: prefix + "-io")
```

The callback keeps `prefix`. The crate may call it on another thread, so it cannot use a list, a dict, a set or an
object: these belong to one thread. Take a number or a text out of them first.

## Rust in a program

A `rust:` block supplies a whole function body. Its Carnelian signature describes the inputs, result and errors.

```python
def energy(data: view list[float]) -> float:
    """The sum of all squares."""
    rust:
        data.iter().map(|x| x * x).sum()
```

Here `data` is `&[f64]`. With `mutable data: view list[float]` it would be `&mut Vec<f64>`, and without `view`
`&Rc<RefCell<Vec<f64>>>`. The result has the type of the [table below](#types-at-the-boundary) too: write
`-> own list[float]` to return a `Vec<f64>`. The compiler treats the result as new and each `mutable` input as
changed.

## In a Cargo project

`carnelian new shop` creates a runnable project. `carnelian new shop --lib` creates a Rust library.
For a Python package, see [For Python](python.md#build-a-wheel).

To add a module to an existing project, put `rank.crn` beside `lib.rs` in `src/` and add these dependencies:

```toml
[dependencies]
carnelian-std = { git = "https://github.com/Kohaku-Lab/Carnelian" }

[build-dependencies]
carnelian = { git = "https://github.com/Kohaku-Lab/Carnelian" }
```

```rust
// build.rs
fn main() {
    carnelian::build("src");
}
```

```rust
// src/lib.rs
include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));
```

Rust can now call `crate::rank` just as if the source were `rank.rs`. For a subdirectory like `src/text/`, use
`include!(concat!(env!("OUT_DIR"), "/text/carnelian.rs"));` in its `mod.rs`.

Call `carnelian_tracebacks::install();` at the start of `main` so stops in `.crn` code print Carnelian tracebacks while pure Rust panics keep Rust's own hook.

`carnelian-std` supplies ordered dicts and sets. Its optional features provide services such as `random`.
Programs that keep data in place with [`own`](#shared-lent-or-handed-over) need `features = ["own"]`.
For `bigint`, add `features = ["bigint"]` to that dependency. `carnelian_std::bigint::BigInt` is `num_bigint::BigInt`.
Add `features = ["random"]` to that dependency when using `std.random`. The
[standard library](../library/README.md) lists the features by module. `carnelian run` and Python imports
select them automatically.

Run `cargo test` to include the `test_` functions. `carnelian cargo check` maps errors in generated Rust back to the
`.crn` lines. Other Cargo commands work after `carnelian cargo` too.

### Your own Rust in a program

Run `carnelian new shop` and `cd shop`. Keep `main()` in `src/shop.crn` and put a Rust function in
`src/catalog.rs`:

```rust
pub fn normalize(name: &str) -> String {
    name.split_whitespace().collect::<String>().to_lowercase()
}
```

In `src/main.rs`, add this line above `include!`:

```rust
pub mod catalog;
```

Use different names for a declared Rust module and a `.crn` file in the same folder. To put
`src/model/x.crn` beside Rust code, declare `pub mod model;` in `src/main.rs` and put
`include!(concat!(env!("OUT_DIR"), "/model/carnelian.rs"));` in `src/model/mod.rs`.
With `src/x.crn` and `src/x/y.crn`, Rust sees `x::y` and Carnelian uses `from .x.y import value`.

Replace `src/shop.crn` with:

```python
from rust.crate.catalog import normalize


def main():
    print(normalize("Green Tea"))
```

`cargo run` prints `greentea`. `rust.crate` names the Rust of this project, so run the project rather
than the `.crn` file alone. To check the whole project, use `carnelian cargo check`.

### Types from the Rust beside it

Run `carnelian new freight --lib` and `cd freight`. Define a ticket in `src/model.rs`:

```rust
#[derive(Clone, Debug, PartialEq)]
pub struct Ticket {
    pub number: i64,
}
```

Add this line to `src/lib.rs` above `include!`:

```rust
pub mod model;
```

Replace `src/freight.crn` with the function that reads it. `rust.crate` means this crate:

```python
from rust.crate.model import Ticket


def summary(ticket: view Ticket) -> str:
    return f"Shipment {ticket.number}"
```

Call the function from `src/main.rs`:

```rust
use freight::model::Ticket;

fn main() {
    let ticket = Ticket { number: 42 };
    println!("{}", freight::summary(&ticket));
}
```

`cargo run` prints `Shipment 42`.

A Rust struct or enum with accessible fields of known types and `Clone`, `Debug` and `PartialEq` works like a
Carnelian type: construct it from fields, update fields and match variants. `pub(crate)` is visible within the
project. Use other types through their functions and methods.

`view Ticket` takes a `&Ticket` and `own Ticket` a `Ticket`, so Rust can pass what it has. Without a word, a
Rust struct is shared like a class: a result `-> Ticket` is an `Rc<RefCell<Ticket>>`.

Rust can use types from `.crn` files in the same build. Put a trait that Rust implements in a `.crn` file without
`rust.crate` imports. Build modules using `rust.crate` with Cargo rather than `carnelian run`.

### Leaving again

`carnelian eject` writes a formatted `.rs` file beside each `.crn` file and replaces `include!` with module
declarations. It removes the compiler from `Cargo.toml` and its call from `build.rs`, deleting the build script
if it has no other work. The `.crn` files stay but no longer participate in the build. Dependencies used by the
generated Rust, including `carnelian-std`, stay in place. Check failures leave the project unchanged.

## Types at the boundary

Public names become Rust items; names starting with `_` stay private. Rust supplies every argument, including
ones with defaults. A function with `raise` returns a `Result`: one declared error is the error type, and
several produce an enum such as `LoadPortError` for `load_port`. A `PathError` that a function gives as the `AppError`
above it is still there: `PathError::try_from(error)` gives it, or the `AppError` back if it is another one.

### Calling a class from Rust

A class `Player` becomes two Rust types. `Player` is the data. `PlayerRef` is a pointer to it: a clone of the
pointer is the same player. `Player` in a `.crn` file means `PlayerRef` unless `view` or `own` stands before it.

Run `carnelian new team --lib` and `cd team`. Replace `src/team.crn` with:

```python
class Player:
    name: str
    hp: int = 100

    def hurt(mutable self, by: int):
        self.hp -= by


def join(mutable team: list[Player], player: Player):
    team.append(player)


def total(team: view list[Player]) -> int:
    return sum(player.hp for player in team)
```

Call it from `src/main.rs`:

```rust
use std::{cell::RefCell, rc::Rc};
use team::{join, total, PlayerRef};

fn main() {
    let ann = PlayerRef::new("Ann".to_owned(), 100);
    let team = Rc::new(RefCell::new(Vec::new()));
    join(&team, &ann);

    ann.hurt(30);
    assert_eq!(team.borrow()[0].borrow().hp, 70);
    println!("{}", total(&team.borrow()));
}
```

`cargo run` prints `70`. Methods are on the pointer and take `&self`, also those with `mutable self`. Read a field
with `ann.borrow().hp` and change it with `ann.borrow_mut().hp = 5`. Let go of the borrow before you call a function
that changes the same object: Rust stops a program that changes what is still borrowed.

`Player::new(...)` makes the data alone, and `PlayerRef::from(player)` or `player.into()` puts it behind a pointer.

A subclass has its parent as a field with the name of that class. For `class Dog(Animal)` read `dog.borrow().animal.name`,
and for a `Puppy` below it `puppy.borrow().dog.animal.name`.

Where a program gives a dog to something that takes an `Animal`, `AnimalRef` can lead to an object of any subclass:
`AnimalRef::from(dog.clone())` is the same dog, and `pet.borrow().name` reads what it has as an animal. `AnimalSelf` is
for an object that is an `Animal` and nothing below. Such a project needs the feature `own` of `carnelian-std`. If only
your Rust does this, write `any Animal` somewhere in the `.crn` files. Without either, both are ordinary classes.

### Shared, lent or handed over

| Parameter | `list[int]` | `list[Player]` | `Player` |
|---|---|---|---|
| `x: T`, `mutable x: T` | `&Rc<RefCell<Vec<i64>>>` | `&Rc<RefCell<Vec<PlayerRef>>>` | `&PlayerRef` |
| `x: view T` | `&[i64]` | `&[PlayerRef]` | `&Player` |
| `mutable x: view T` | `&mut Vec<i64>` | `&mut Vec<PlayerRef>` | `&mut Player` |
| `x: own T` | `Vec<i64>` | `Vec<PlayerRef>` | `Player` |

- Without a word, a list, dict, set or object is shared. The function may keep it, and everyone who has it sees changes.
- `view` lends it for the call. The function cannot keep it.
- `own` hands it over. As a result, `-> own list[Player]` gives a `Vec<PlayerRef>` and `-> list[Player]` an
  `Rc<RefCell<Vec<PlayerRef>>>`.
- Each word is about the thing right behind it. `list[own Player]` puts the data itself in the list, so
  `view list[own Player]` takes a `&[Player]` and `own list[own Player]` is a `Vec<Player>`.

With `view` and `own` in the signature, a function takes and gives the types that Rust code has anyway:

```python
class Reading:
    place: str
    degrees: float


def warmest(readings: view list[own Reading]) -> own list[str]:
    best = sorted(range(len(readings)), key=lambda i: readings[i].degrees, reverse=True)
    return [readings[i].place for i in best[:3]]
```

Rust sees `pub fn warmest(readings: &[Reading]) -> Vec<String>`.

Once a program has a `list[own Player]`, a field `own Player` or a parameter `view Player`, its functions take a plain
`player: Player` as `&dyn At<Player>`. Call them with `&ann` as before: `PlayerRef` is one of the types that this
accepts. In a Cargo project such a program needs `features = ["own"]` on `carnelian-std`; the build says so if it
is missing.

A `view list[Player]` stays `&[PlayerRef]` until a call in the program gives it a `list[own Player]`. That function then
takes `&[impl Cell<Player>]`, and with `mutable` a `&mut Vec<impl Cell<Player>>`. `Cell` is in `carnelian_std::own`, and
both `PlayerRef` and `Player` are such cells, so `&team.borrow()` and `&players` fit without a change.

### Traits and open types

A trait is a trait of Rust, and `[T]` is a type parameter:

```python
trait Discount:
    def reduced(self, price: float) -> float


struct Percent:
    part: float


struct Voucher:
    worth: float


implement Discount for Percent:
    def reduced(self, price: float) -> float:
        return price * (1 - self.part)


implement Discount for Voucher:
    def reduced(self, price: float) -> float:
        return max(price - self.worth, 0.0)


def best_price(price: float, discounts: list[any Discount]) -> float:
    return min([one.reduced(price) for one in discounts]) if discounts else price


def top[T](items: list[T], count: int, score: (T) -> float) -> list[T]:
    return sorted(items, key=lambda item: score(item), reverse=True)[:count]
```

Rust can call these functions, and implement `Discount` for types of its own:

```rust
pub trait Discount: std::fmt::Debug + 'static {
pub fn best_price(price: f64, discounts: &crn::Shared<Vec<std::rc::Rc<dyn Discount>>>) -> f64 {
pub fn top<T: Clone>(
    items: &crn::Shared<Vec<T>>,
    count: i64,
    score: &std::rc::Rc<dyn Fn(&T) -> f64>,
) -> crn::Shared<Vec<T>> {
```

### Every type

| Carnelian | In a field or a result | As a parameter |
|---|---|---|
| `int`, `float`, `bool` | `i64`, `f64`, `bool` | same |
| `u8`, `i32`, `f32` and other sized numbers | same width | same |
| `bigint` | `carnelian_std::bigint::BigInt` | `&BigInt` |
| `str` | `String` | `&str` |
| `bytes` | `Vec<u8>` | `&[u8]` |
| `list[T]` | `Rc<RefCell<Vec<T>>>` | a reference to that |
| `dict[K, V]`, `set[T]` | `Rc<RefCell<carnelian_std::Dict<K, V>>>`, `Rc<RefCell<carnelian_std::Set<T>>>` | a reference to that |
| `class` or `struct` `Player` | `PlayerRef` | `&PlayerRef` |
| `tuple[A, B]` | `(A, B)` | `&(A, B)`, or by value if it is small and all parts are numbers or `bool` |
| enum, union | the enum | a reference to it, or by value if no variant has fields |
| `T \| None` | `Option<T>` | `&Option<T>`, or by value for a number or `bool` |
| `any Shape` | `Rc<dyn Shape>` | `&Rc<dyn Shape>` |
| `(int) -> int` | `Rc<dyn Fn(i64) -> i64>` | a reference to that |

`T` in this table is the type in the second column: `list[Player]` is an `Rc<RefCell<Vec<PlayerRef>>>`, and
`list[int] | None` an `Option<Rc<RefCell<Vec<i64>>>>`.

- `-> view Player` gives the same `PlayerRef` as `-> Player`, `-> list[view Player]` the same as `-> list[Player]`, and
  `-> view str` a `String`. The word says to Carnelian code that the result is there to look at. An item of a
  `list[own Player]` has no `PlayerRef`, so it cannot be a `-> view Player`.
- An object with `next: Node | None` has a field of the type `Option<NodeRef>`.
- Both `Player` and `PlayerRef` have `new`. If all fields have defaults, both have `Default` as well.
- A number such as `Item.LIMIT` becomes `ItemRef::LIMIT`, and a list constant `Item.TAGS` the function `ItemRef::TAGS()`.
- A constant has capital letters: `limit = 3` becomes `LIMIT`. One with a list, a dict, a set or an object in it
  belongs to the thread that reads it first; another thread that reads it stops.
- Enums keep their variant names, and fields of a variant have names: `Way::Ship { address }`. A union such as
  `int | str` becomes the enum `IntOrStr`, shared by the project's modules. `type Id = int | str` names it `Id`.
  `type EventNo = distinct u64` creates a tuple struct.
- `*items: int` and `**options: int` take `&Rc<RefCell<Vec<i64>>>` and
  `&Rc<RefCell<carnelian_std::Dict<String, i64>>>` in declaration order.
- `Rc` stays on one thread. For work on several threads, let a function take and give plain values, `view` or `own`.
- Rust can convert a `Dict` or `Set` to and from the `indexmap` crate with the `indexmap` feature.

## Async calls

Use `await` for an `async fn`, a function returning `impl Future<Output = T>`, or a concrete
future such as the one returned by `tokio::time::sleep`. The value of `await` is the result of
the call. If that result is a `Result`, handle the error as usual.

If a Rust value implements `Future`, you can also wait on its name. For example,
`print(await job or stop)` waits for a Tokio `JoinHandle` and prints the task's return value.
A cancelled or panicked task raises `JoinError` at the wait. Waiting consumes the handle:
wait once and keep the result if you need it again. This does not make a call to a Carnelian
`async def` a value you can store for later.

For a Rust parameter that expects a future, pass the async call directly. For example, with
`from rust.tokio import spawn`, `first = spawn(slow("tea", 60))` starts a task and returns
its handle. You can start `second = spawn(slow("milk", 20))` before `await first or stop`.
The arguments are evaluated before handing the work to Tokio. A task must handle its own
errors so that the wait has only `JoinError` to report. Do not put a `finally` that must run
on cancellation around a wait in a spawned function: Tokio can drop the work when aborted.

A task can take a list, dictionary or set of plain data. For `spawn(count(words))`, write
`async def count(words: own list[str]) -> int:`. A local async function or a `thread.spawn`
lambda that uses `words` takes it when you start the job. If another name still holds the list,
give the job a separate list with `words.copy()` first. For records, `list[own Player]` keeps
the data in the list instead of sharing the players with the calling thread.

A `futures_util` stream mapper can return an async call directly if the stream goes to
`buffered(n)`. This starts at most `n` jobs at once and yields results in input order. Use a
positive limit. A typed list such as `rows: list[Row] = await jobs.buffered(2).try_collect() or stop`
collects a stream of fallible calls. The first error in that order stops the collection.

The [inventory client](../../tests/projects/fetched/src/fetched.crn) sets request headers,
awaits `send()`, checks the HTTP status, then reads
`await checked.json[Stock]() or raise`. It uses `reqwest` with `json`, `serde` with `derive`
and `tokio` with `rt,time,net`. The loop waits for each shop before contacting the next one.
For a mapping of names to strings, use `data = await reply.json[dict[str, str]]() or stop`.
Use `reply.json[list[User]]()` with `@derive(Deserialize)` on `User`. Serde maps `dict` to a map
and `set` to a sequence, preserving insertion order. A repeated key updates its value in place.
Single files enable the `serde` feature of `carnelian-std` when needed. In a Cargo project, add
`"serde"` to that dependency's `features` list when reading or writing dictionaries or sets.

For an unknown shape, import `Value` from `rust.serde_json` and use
`data = await reply.json[Value]() or stop`.
To use `std.json` instead, read `body = await reply.text() or stop`, then `parse_json(body) or stop`.

Import `StatusCode` directly from `rust.reqwest`. `reply.status().as_u16()` gives the numeric code.
Compare it by name with `reply.status() == StatusCode.NOT_FOUND`. A public associated constant
such as `Duration.ZERO` or `Ipv4Addr.LOCALHOST` is a value you can pass to a function. In a
`match`, use a guard: `case value if value == StatusCode.NOT_FOUND:`.

`StatusCode.from_u16(404) or stop` converts a number back to a status. The error for an
invalid code belongs to `http` and `reqwest` does not re-export it. Handle it at the call
with `or stop`.

Both `rust.tokio.fs.write` and `rust.std.fs.write` take `AsRef<[u8]>` for the contents. Pass
`str` to write UTF-8 or `bytes` to write the bytes unchanged. A Rust parameter declared `&[u8]`
still requires `bytes`.

## How much of a crate

Most public functions and methods of common crates can be called, and not all. Crates whose signatures are made of
unusual bounds, such as `ndarray`, `rayon` and `itertools`, fit least. Whole programs with web servers, SQLite, parallel search and
TCP are in [`tests/projects/`](../../tests/projects/): [an echo server](../../tests/projects/two_client_echo/main.crn), for example.

[When a crate does not fit](../rust/when-stuck.md) says what to do.

[The language](README.md) · [Functions and types](abstractions.md) · [For Python](python.md)
