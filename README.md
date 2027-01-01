# Carnelian

Carnelian reads like Python and compiles to Rust. In a Rust project it takes the place that Python has beside Rust:
you start the program in it, join crates with it, and write what changes often. It is checked before it runs, and
there is no runtime.

```python
"""Reads the log of a shop, and tells who spent the most."""

from rust.regex import Regex

export Event, BadLine, read_log, best_customers to python


enum Event:
    Login(user: str)
    Paid(user: str, amount: float)


class BadLine(Exception):
    number: int


def read_log(path: str) -> list[Event] raise IoError, BadLine:
    """The events of a log. Lines with no time in front are left out."""
    time = Regex(r"^\d{2}:\d{2} ") or stop
    events: list[Event] = []

    with (open(path) or raise) as file:
        for number, line in enumerate(file or raise, 1):
            if not time.is_match(line):
                continue
            match line.split():
                case [_, "login", user]:
                    events.append(Event.Login(user))
                case [_, "paid", user, amount]:
                    events.append(Event.Paid(user, float(amount) or raise BadLine(number)))
                case _:
                    raise BadLine(number)
    return events


def best_customers(events: list[Event], limit: int = 3) -> list[str]:
    """Who spent the most, and how much."""
    spent: dict[str, float] = {}
    for event in events:
        match event:
            case Event.Paid(user, amount):
                spent[user] = spent.get(user, 0.0) + amount
            case Event.Login(_):
                pass

    best = sorted(spent.items(), key=lambda one: one[1], reverse=True)[:limit]
    return [f"{user} spent {total:.2f}" for user, total in best]
```

`Regex` is [the crate](https://crates.io/crates/regex), and nobody wrote a binding for it. `raise` and `or raise` stand
wherever something can go wrong, and a call that says nothing about it is not compiled. Let this be `shop.log`:

```log
09:00 login ann
09:02 paid ann 12.50
-- a new day --
09:05 paid bo 30
09:07 login cid
09:12 paid ann 5
```

**Rust** calls `shop.crn` as a module with functions, an `enum` and a `Result`:

```rust
use shop::{best_customers, read_log, Event};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let events = read_log("shop.log")?;
    let is_login = |event: &&Event| matches!(event, Event::Login { .. });
    let logins = events.borrow().iter().filter(is_login).count();
    println!("{logins} logins, {:?}", best_customers(&events, 2).borrow());
    Ok(())
}
```

**Python** gets the same module with one `export` line in `shop.crn`. The editor sees the types, and an error
becomes an exception:

```py
from shop import BadLine, best_customers, read_log

try:
    events = read_log("shop.log")
    print(best_customers(events, limit=2))  # ['bo spent 30.00', 'ann spent 17.50']
except BadLine as error:
    print(f"line {error.number} makes no sense")
```

### What you did not write

| In the program | In the Rust that it becomes |
|---|---|
| `raise IoError, BadLine` | an `enum` of the two, with `Display`, `Error` and a `From` for each |
| `float(amount) or raise BadLine(number)` | a `match`, and the first error is kept as the cause of the new one |
| `events: list[Event]` | `&crn::Shared<Vec<Event>>`, a list that others may have too; with `view` before it, `&[Event]` |
| `export ... to python` | the binding, the type stub, and an exception for the error |

These 47 lines become about 150 lines of Rust, and the binding comes on top. There is no runtime. Dicts, sets and what
`yield` and `own` need come from one small crate, `carnelian-std`, and `carnelian eject` leaves you with the Rust alone.

Loops over numbers and objects gain most: to find the closest two of 3,000 places takes Python 816 ms, and this 24 ms
([measure it](tests/speed/places.py)). A program that reads a million lines took 0.19 seconds in Python and
0.07 seconds in Carnelian.

**Status: early.** What the [table below](#what-works) names works and is tested; the language still changes.

## Any Rust crate, without the punctuation

To ask a database for one number, Rust writes this:

```rust
Ok(db.query_row(sql, [], |row| row.get(0))?)
```

In Carnelian the same crate gets a method for it, once:

```python
from rust.rusqlite import Connection, Error as SqlError
from rust.rusqlite.types import FromSql


implement Connection:
    def scalar[T: FromSql](self, sql: str) -> T raise SqlError:
        """The only value that a question gives."""
        return self.query_row(sql, (), lambda row: row.get(0) or raise) or raise


def is_empty(db: Connection) -> bool raise SqlError:
    users = db.scalar[int]("SELECT COUNT(*) FROM users") or raise
    return users == 0
```

`from rust.` reads what a crate offers from the crate itself, and the compiler checks each call against it. What Rust brings
along is there in the same way: `from rust.std.fs import File`. [How much of a crate](docs/language/rust.md#how-much-of-a-crate)
can be used is measured.

## The Rust it becomes

```python
class User:
    name: str
    score: float
    active: bool = True


def top_names(users: list[User], limit: int = 10) -> list[str]:
    active = [u for u in users if u.active]
    active.sort(key=lambda u: u.score, reverse=True)
    return [u.name for u in active[:limit]]
```

`carnelian build` makes Rust that a person can read, too:

```rust
pub fn top_names(users: &crn::Shared<Vec<UserRef>>, limit: i64) -> crn::Shared<Vec<String>> {
    let mut active: Vec<UserRef> = users
        .borrow()
        .iter()
        .filter(|&u| u.borrow().active)
        .map(|u| u.clone())
        .collect();
    crn::sort_by_key(
        &mut active,
        |u| u.borrow().score,
        |a, b| crn::order(*b, *a, 9),
    );
    crn::shared(
        crn::slice(&active, 0, limit)
            .iter()
            .map(|u| u.borrow().name.clone())
            .collect(),
    )
}
```

Without another word it works as in Python: whoever has the list has the same one. `UserRef` is a handle to a `User`,
which is a plain `struct`.

Where it has to be fast, or Rust calls it, say so in the first line. The lines below it stay as they are:

```python
def top_names(users: view list[User], limit: int = 10) -> own list[str]:
```

```rust
pub fn top_names(users: &[UserRef], limit: i64) -> Vec<String> {
```

There is no runtime to depend on. `crn` is a small module at the end of the same file, with only the helpers that
this file needs: here `Shared`, which several names can hold, `sort_by_key`, which asks for each key once, `slice`,
which counts as Python does, and `order`, which stops at a NaN and names the line, the `9`.

Nobody has to think about who owns what. Without a word a list or an object is shared. `view` only lends it, `own` hands
it over, and the compiler checks that the function keeps to it.

## What is refused

Where a program could do something that its reader does not expect, it is not compiled, and the message
offers the words that repair it. A kind that nobody thought of is found before the program runs:

```python
# Refused: what about vouchers?
enum Payment:
    Cash
    Card(number: str)
    Voucher(code: str)


def label(payment: Payment) -> str:
    match payment:
        case Payment.Cash:
            return "cash"
        case Payment.Card(number):
            return f"card {number}"
```

```text
refused.crn:9:11: type: there is no case for `Payment.Voucher(_)`
  |
9 |     match payment:
  |           ^^^^^^^
  = say what happens then:                case Payment.Voucher(_):
  = say what happens in every other case: case _:
```

A function that changes what it is given has to say so:

```python
# Refused: the list of the caller would change.
def best(scores: list[float], count: int) -> list[float]:
    scores.sort(reverse=True)
    return scores[:count]
```

```text
refused.crn:3:5: type: `scores` belongs to the caller, who would see the change
  |
3 |     scores.sort(reverse=True)
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^
  = say so in the first line: mutable scores: list[float]
  = change one of your own:   own = clone(scores)
```

And so is a call that can fail, when nothing says what happens then:

```python
# Refused: the file may not be there.
def first_line(path: str) -> str:
    return read_text(path).split("\n")[0]
```

```text
refused.crn:3:12: error: this may raise `IoError`, and nothing says what happens then
  |
3 |     return read_text(path).split("\n")[0]
  |            ^^^^^^^^^^^^^^^
  = pass it on to the caller:   read_text(path) or raise
  = raise an error of your own: read_text(path) or raise SomeError(...)
  = end the program there:      read_text(path) or stop
```

## Errors

A function says in its first line which errors it can `raise`, and each call that can fail says what happens
then.

```python
class ConfigError(Exception):
    pass


def load_port(path: str) -> int raise ConfigError, ParseError:
    text = read_text(path) or raise ConfigError("cannot read the config")
    return int(text.strip()) or raise


def port_or_stop(path: str) -> int:
    return load_port(path) or stop


def port_or_default(path: str) -> int:
    try:
        return load_port(path)
    except (ConfigError, ParseError) as error:
        print(f"{path}: {error}")
        return 8080
```

- `or raise` passes the error on to the caller.
- `or raise ConfigError(...)` raises an error of your own, and the first one is its cause.
- `or stop` ends the program and names the line, the error and its causes.
- `try`, `except`, `else` and `finally` do what they do in Python.

In Rust, `load_port` gives a `Result<i64, LoadPortError>`, and `LoadPortError` is an `enum` of the two.

## Words of its own

| Word | Meaning |
|---|---|
| [`mutable`](docs/language/README.md#what-a-function-changes) | The caller sees the changes. |
| [`own`](docs/language/README.md#to-hand-over) | Hand over the thing itself, as an argument or a result, or keep it in a field or a list. |
| [`view`](docs/language/README.md#only-lent) | Only lend an argument, or return a reference to part of one. |
| [`any`](docs/language/abstractions.md#traits) | Accept any implementation or subclass. |
| [`raise`](docs/language/README.md#errors) | List the errors a caller may receive. |
| [`or raise`](docs/language/README.md#errors) | Pass the error on. |
| [`or stop`](docs/language/README.md#errors) | End the program and report the error. |
| [`implement`](docs/language/abstractions.md#structs-and-adding-methods) | Add methods to a type. |
| [`distinct`](docs/language/abstractions.md#distinct-types) | Make a new type rather than an alias. |
| [`export`](docs/language/python.md) | Let Python use these names. |

## One line for many cases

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

- A `trait` says what a type can do, and `any Discount` is a value of any type that does it. A `struct` only holds
  things; `implement` adds what it can do, also to types that were there before, such as `int`.
- `top[T]` works for a list of anything. `score` is a function, and `lambda` or a `def` inside of another function
  makes one: `top(["fig", "banana"], 1, lambda word: float(len(word)))`.
- A class can be a kind of another, with `super()` and `any Account`. `__add__`, `__lt__`, `__len__` and others say what
  `+`, `<` and `len` do with it, and `with` closes what was opened.

In Rust these are a trait and two functions, and Rust can use and implement them, too:

```rust
pub trait Discount: std::fmt::Debug + 'static {
pub fn best_price(price: f64, discounts: &crn::Shared<Vec<std::rc::Rc<dyn Discount>>>) -> f64 {
pub fn top<T: Clone>(
    items: &crn::Shared<Vec<T>>,
    count: i64,
    score: &std::rc::Rc<dyn Fn(&T) -> f64>,
) -> crn::Shared<Vec<T>> {
```

[Functions, types and what they share](docs/language/abstractions.md) has all of it.

## With Rust and with Python

- `export` names what Python may use, and that goes into a wheel with type stubs. Python can use `match` on such an enum, and
  `+`, `len` or `with` on an object that has them. Other threads of Python run while a long function does.
  [For Python](docs/language/python.md)
- In a Cargo project one line in `build.rs` turns every `.crn` file into a module, and Rust calls it like any
  other. [In a Cargo project](docs/language/rust.md#in-a-cargo-project)
- Where a few lines have to be Rust, a function can be [written in it](docs/language/rust.md#rust-in-a-program).
- `carnelian eject` leaves a project with the Rust it became, and without Carnelian.
  [Leaving again](docs/language/rust.md#leaving-again)

## What works

| | Today | Not yet |
|---|---|---|
| Functions | defaults, named and starred arguments, `mutable`, `own`, `view`, generics, decorators, lambdas, functions in lists, dicts and fields, [`async def` and `await`](docs/language/README.md#waiting-for-a-result), `together`, `yield` | `yield from`, an inner function that changes what it is given |
| Types | numbers including `bigint`, text, bytes, lists, dicts, sets, tuples, `T \| None`, `int \| str`, aliases and distinct types | |
| Classes | fields, constants, `__init__`, `@staticmethod`, `@classmethod`, operators, `Node \| None`, inheritance across files with `super()` | |
| Traits | `trait`, `implement`, `any`, adding methods to existing types, `@derive` | a generic class implementing a trait |
| Enums and unions | recursive enums, `isinstance`, exhaustive `match`, matching fields of a class in a union | |
| Errors | `raise`, `or raise`, `or stop`, `try`, `except`, `else`, `finally`, `with`, `assert` | |
| Expressions | unpacking, comprehensions, slices, sorting, f-strings, bit operations | |
| Files | relative imports, private names, constants, reading and writing text or bytes | |
| [Standard library](docs/library/README.md) | regular expressions, dates, numbers, collections, data formats, paths, processes, signals and more | time zones by name |
| [Rust crates](docs/language/rust.md#rust-crates) | `from rust.regex import Regex`, `from rust.std.fs import File`, [coverage by crate](docs/language/rust.md#how-much-of-a-crate) | |
| [Python bindings](docs/language/python.md) | functions, classes, enums and exceptions | passing callbacks, unions or subclasses across the boundary |

[The language](docs/language/README.md) describes what works,
[functions, types and what they share](docs/language/abstractions.md) goes on from there, and
[the grammar](docs/language/grammar.md) is beside them. An `int` has 64 bits: a result that does not fit stops
the program and names the line. For larger integers start with a `bigint`, as in `bigint(2) ** 200`.

## Try it

You need Rust, Python 3.11 or later and [uv](https://docs.astral.sh/uv/). In a copy of this repository:

```sh
uv venv
source .venv/bin/activate      # on Windows: .venv\Scripts\activate
uv pip install -e ".[dev]"
```

Then start a new project (`--lib` for a Rust library, `--python` for a Python package):

```console
$ carnelian new shop
Created shop/
  cd shop
  carnelian run src/shop.crn
  cargo test
```

Or run an example in this repository directly. `carnelian run` runs the function `main()` of a file, together with the
files that it takes names from:

```console
$ carnelian run examples/language/enums/enums.crn
Shape.Circle(radius=1.0) 3.14
Shape.Rectangle(width=4.0, height=2.5) 10.0
Shape.Point 0.0
4.0
{Direction.North: 2, Direction.East: 2, Direction.South: 1, Direction.West: 1}
True
14
```

| Command | What it does |
|---|---|
| `carnelian new NAME` | starts a new project (`--lib` for a Rust library, `--python` for Python bindings) |
| `carnelian run FILE.crn` | runs the file's `main()` with the arguments after it; use `cargo run` for [Rust in the same project](docs/language/rust.md#your-own-rust-in-a-program) |
| `carnelian run --release FILE.crn` | the same, built to be fast |
| `carnelian check FILE.crn` | checks the file and its imports against the project's dependencies without running it |
| `carnelian build FILE.crn` | shows the Rust of a file, or writes it with `-o`, laid out by `rustfmt` |
| `carnelian wasm FILE.crn` | builds `FILE.wasm` beside the source; `-o` chooses the file, `--release` optimizes it, and `--target` chooses the WebAssembly target |
| `carnelian cargo ...` | runs Cargo on the project and points errors in generated Rust back to the `.crn` lines |
| `carnelian stubs FILE.crn` | writes the type stub for Python |
| `carnelian eject` | lets a project go on without Carnelian |
| `carnelian format FILE.crn` | lays a file out, as Black does it for Python; with `--check` it says which ones would change |
| `carnelian explain FILE.crn` | says what a program copies, on which line, and why |
| `carnelian serve` | tells an editor what is wrong, while you write |

For a program that prints, run `rustup target add wasm32-wasip1` once, then `carnelian wasm hello.crn --target wasm32-wasip1`.
A WASI host supplies the clock and grants access to directories. The default, `wasm32-unknown-unknown`, needs
`rustup target add wasm32-unknown-unknown`; it has no console or files, and reading a clock can trap.
Synchronous `together` needs threads and the async runtime needs networking; use `carnelian run` for these.
Target checks cover whole files, including unused functions in local imports.

### From Python

Two lines let Python import `.crn` files where it would find `.py` files. A file is compiled when it is imported for the first
time, and again when it changed:

```py
import carnelian

carnelian.allow_imports()

from shop import best_customers, read_log
```

That needs cargo, so it is for your own machine. Others get a wheel, [built with maturin](docs/language/python.md#build-a-wheel).

### In an editor

The extension for VS Code in [`editors/vscode`](editors/vscode/README.md) has the colors, and shows each mistake at its place
with the words that repair it, before the file is saved. It lays a file out, too. Any other editor that speaks the Language
Server Protocol can start `carnelian serve` itself.

## Examples

The [showcases](examples/README.md#showcases) include a spinning gemstone, a WAV synthesizer and a falling-sand simulation.

The language, one topic in each file, in reading order:

| Topic | What it shows |
|---|---|
| [Functions](examples/language/functions/functions.crn) | parameters, defaults, what comes back |
| [Numbers](examples/language/numbers/numbers.crn) | `int`, `float`, division and rounding |
| [Choices](examples/language/choices/choices.crn) | `if`, `and` and `or`, what counts as true |
| [Loops](examples/language/loops/loops.crn) | `for`, `while`, `range`, `enumerate`, `zip` |
| [Independent calls](examples/language/together/together.crn) | `together` blocks and comprehensions |
| [Texts](examples/language/texts/texts.crn) | f-strings, taking texts apart and together |
| [Templates](examples/language/templates/templates.crn) | escape values in HTML without escaping the tags |
| [Iterators](examples/language/iterators/iterators.crn) | yield one song at a time from a playlist |
| [Lists](examples/language/lists/lists.crn) | comprehensions, slices, sorting, sums |
| [Tuples](examples/language/tuples/tuples.crn) | several values at once, and names for their parts |
| [Dicts](examples/language/dicts/dicts.crn) | looking up, counting, grouping |
| [Sets](examples/language/sets/sets.crn) | what is there or not, and what two have in common |
| [None](examples/language/none/none.crn) | what may not be there: `T \| None`, `is None`, `or` |
| [Classes](examples/language/classes/classes.crn) | fields, methods, objects in objects |
| [Matching](examples/language/matching/matching.crn) | `match` with values, lists, names and conditions |
| [Enums](examples/language/enums/enums.crn) | values that are one of several kinds |
| [Changes](examples/language/changes/changes.crn) | what a function may change: `mutable`, `own` |
| [Sharing](examples/language/sharing/sharing.crn) | two names for one list, and `clone` |
| [Lambdas](examples/language/lambdas/lambdas.crn) | functions that are given to functions: `lambda`, `def` inside, `(T) -> bool` |
| [Generics](examples/language/generics/generics.crn) | functions and classes for any type: `[T]`, `[T: Ordered]` |
| [Errors](examples/language/errors/errors.crn) | `raise`, `or raise`, `or stop` |
| [Retry](examples/language/retry/retry.crn) | a function that can fail, and a decorator that tries again |
| [Trying](examples/language/trying/trying.crn) | `try`, `except`, `else`, `finally` |
| [Traits](examples/language/traits/traits.crn) | what different types can do in the same way: `trait`, `struct`, `implement`, `any` |
| [Extending](examples/language/extending/extending.crn) | methods for types that were there before, such as `int` |
| [Inheritance](examples/language/inheritance/inheritance.crn) | classes that are a kind of another: `super()`, `__init__` |
| [Operators](examples/language/operators/operators.crn) | methods that the language calls: `__add__`, `__lt__`, `__len__` |
| [Opening](examples/language/opening/opening.crn) | `with open(path) as file:`: files, read and written line by line |
| [Resources](examples/language/resources/resources.crn) | `with`: what has to end, however its lines are left |
| [Closing](examples/language/closing/closing.crn) | `__exit__`: commit on success and roll back on failure |
| [Constants](examples/language/constants/constants.crn) | names for values and types, `assert` |
| [Files](examples/language/files/files.crn) | a program of several files |
| [Library](examples/language/library/library.crn) | the standard library: `from std.json import parse`, and twenty more modules |
| [Bytes](examples/language/bytes/bytes.crn) | `bytes`, bits, and small numbers such as `u8` |
| [Crates](examples/language/crates/crates.crn) | using a Rust crate: `from rust.regex import Regex` |
| [Standard](examples/language/standard/standard.crn) | what Rust brings along: files, writers, time, `HashMap` |
| [Python](examples/language/python/python.crn) | `export ... to python`: functions, classes and errors for Python |

Whole programs that are Carnelian alone. `carnelian run examples/programs/json/main.crn` runs the first:

| Program | What it does |
|---|---|
| [JSON](examples/programs/json/) | reads JSON, looks into it, and writes it again |
| [Tasks](examples/programs/tasks/) | understands typed lines and keeps a list of things to do |
| [Maze](examples/programs/maze/) | finds the shortest way through a maze, for one who swims and one who does not |
| [Ledger](examples/programs/ledger/) | keeps the accounts of a household, with interest and fees |
| [Journal](examples/programs/journal/) | keeps a journal in a file, and tells what is in it |
| [Weather](examples/programs/weather/) | reads a table of measurements, and writes a chart or JSON, as its arguments say |
| [Checks](examples/programs/checks/) | runs due repository or release checks on a schedule and logs failures |
| [Invoices](examples/programs/invoices/) | calculates exact client invoices, discounts, and taxes from CSV |

Modules that a Rust `main.rs` beside them uses:

| Program | What it does |
|---|---|
| [Word count](examples/programs/word_count/) | counts words and prints a report |
| [Text table](examples/programs/text_table/) | makes a Markdown table from text with commas |
| [Heat](examples/programs/heat/) | lets heat spread over a plate |
| [Timetable](examples/programs/timetable/) | gives the talks of a day their rooms |
| [Inventory](examples/programs/inventory/) | sells, fills up and reduces prices |
| [Settings](examples/programs/settings/) | reads and checks a file |
| [Calculator](examples/programs/calculator/) | works out formulas |

[The examples](examples/README.md) say more about them.

## Layout

| Folder | What is there |
|---|---|
| `src/carnelian-rust/` | the compiler, one crate with a module for each stage |
| `src/carnelian-std/` | the types that Rust has no equal for, such as dicts that keep their order, a small crate of its own that programs use |
| `src/carnelian-binding/` | the extension module, which lets Python call the compiler |
| `src/carnelian/` | the Python package |
| `tests/compiler/`, `tests/python/` | tests of the crate and of the package |
| `tests/corpus/` | programs with what they must become, or the message they must give |
| `docs/language/` | what a program can say, and the grammar |
| `docs/library/` | the modules of the standard library, which are in `src/carnelian-rust/stdlib/` |
| `docs/internals/` | how the compiler works, and why |
| `examples/` | the language by topic, and whole programs |
| `editors/vscode/` | the extension for VS Code |

## Development

```sh
cargo test --all-features
pytest
```

The install builds the extension module, so run it again after a change of the Rust source.

## License

Apache-2.0
