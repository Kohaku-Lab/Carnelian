# Carnelian

A statically typed language that reads like Python and compiles to Rust. Somebody who does not know its
rules can still read what a program does.

**Status: early.** `.crn` files work [beside the `.rs` files of a Cargo project](docs/language/README.md#in-a-cargo-project),
and Python can use them with [`@python`](docs/language/README.md#for-python). Each file stands alone so far.

## A first example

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

`carnelian build` makes this Rust of it:

```rust
#[derive(Clone, Debug, PartialEq)]
pub struct User {
    pub name: String,
    pub score: f64,
    pub active: bool,
}

impl User {
    pub fn new(name: String, score: f64, active: bool) -> Self {
        Self { name, score, active }
    }
}

pub fn top_names(users: &[User], limit: i64) -> Vec<String> {
    let mut active = Vec::new();
    for u in users {
        if u.active {
            active.push(u);
        }
    }
    active.sort_by(|&a, &b| crn::order(b.score, a.score, 9));
    let mut out = Vec::new();
    for &u in crn::slice(&active, 0, limit) {
        out.push(u.name.clone());
    }
    out
}
```

`crn` is a small module at the end of the same file. It holds only the helpers that this file needs: here
`slice`, which counts as Python does, and `order`, which stops at a NaN and names the line, the `9`.

## Errors

A function says in its first line which errors it `raises`, and each call that can fail says what happens
then.

```python
class ConfigError(Exception):
    pass


def load_port(path: str) -> int raises ConfigError, ParseError:
    text = read_text(path) or raise ConfigError("cannot read the config")
    return int(text.strip()) or raise


def port_or_stop(path: str) -> int:
    return load_port(path) or stop
```

- `or raise` passes the error on to the caller.
- `or raise ConfigError(...)` raises an error of your own, and the first one is its cause.
- `or stop` ends the program and names the line, the error and its causes.

In Rust, `load_port` gives a `Result<i64, LoadPortError>`, and `LoadPortError` is an `enum` of the two.

## What is refused

Where a program could do something that its reader does not expect, it is not compiled, and the message
offers the words that repair it. A function that changes what it is given has to say so:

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
  |     ^^^^^^
  = say so in the first line: mutable scores: list[float]
  = change one of your own:   own = [one for one in scores]
```

So is a call that can fail, when nothing says what happens then:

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

## What works

| Today | Not yet |
|---|---|
| functions with defaults and named arguments | constants and other code outside of functions |
| classes with fields and methods | inheritance, traits, enums, `match` |
| `int`, `float`, `bool`, `str`, `list`, `dict`, `T \| None` | `set`, `tuple`, generic functions |
| comprehensions, slices, sorting, f-strings | several names in one `=` |
| `raises`, `or raise`, `or stop` | `try` and `except`, `with` |
| `mutable`, `take`, `clone` | |
| `rust:`, a function written in Rust | |
| types and functions of [Rust crates](docs/language/README.md#rust-crates), by `from rust.regex import Regex` | the generic ones, and those that change a value |
| modules beside `.rs` files in a Cargo project, by a line in `build.rs` | a module uses another one |
| Rust calls a module, and Python does (`@python`) | |

[The language](docs/language/README.md) describes all that works, and
[the grammar](docs/language/grammar.md) is beside it. An `int` has 64 bits: a result that does not fit stops
the program and names the line.

## Try it

You need Rust, Python 3.10 or later and [uv](https://docs.astral.sh/uv/). In a copy of this repository:

```sh
uv venv
source .venv/bin/activate      # on Windows: .venv\Scripts\activate
uv pip install -e ".[dev]"
```

Then run an example. `carnelian run` runs the function `main()` of a file:

```console
$ carnelian run examples/language/functions/functions.crn
Hello, Ann!
7.5
105.0
120.0
52.5
45 40
365 366
```

`carnelian check FILE.crn` says what is wrong with a file and does not run it. `carnelian eject` lets a project
[go on without Carnelian](docs/language/README.md#leaving-again), with the Rust it became.

To use a module from Rust, let `build.rs` turn the `.crn` files into Rust;
[In a Cargo project](docs/language/README.md#in-a-cargo-project) says how. By hand it goes like this:

```sh
carnelian build examples/programs/word_count/word_count.crn -o examples/programs/word_count/word_count.rs
cargo run --manifest-path examples/programs/Cargo.toml --bin word_count
```

## Examples

The language, one topic in each file:

| Topic | What it shows |
|---|---|
| [Functions](examples/language/functions/functions.crn) | parameters, defaults, what comes back |
| [Numbers](examples/language/numbers/numbers.crn) | `int`, `float`, division and rounding |
| [Choices](examples/language/choices/choices.crn) | `if`, `and` and `or`, what counts as true |
| [Loops](examples/language/loops/loops.crn) | `for`, `while`, `range`, `enumerate`, `zip` |
| [Lists](examples/language/lists/lists.crn) | comprehensions, slices, sorting, sums |
| [Dicts](examples/language/dicts/dicts.crn) | looking up, counting, grouping |
| [None](examples/language/none/none.crn) | what may not be there: `T \| None`, `is None`, `or` |
| [Texts](examples/language/texts/texts.crn) | f-strings, taking texts apart and together |
| [Classes](examples/language/classes/classes.crn) | fields, methods, objects in objects |
| [Changes](examples/language/changes/changes.crn) | what a function may change: `mutable`, `take` |
| [Sharing](examples/language/sharing/sharing.crn) | two names for one list, and `clone` |
| [Errors](examples/language/errors/errors.crn) | `raises`, `or raise`, `or stop` |
| [Crates](examples/language/crates/crates.crn) | using a Rust crate: `from rust.regex import Regex` |
| [Python](examples/language/python/python.crn) | `@python`: functions, classes and errors for Python |

Whole programs, each with a Rust `main.rs` that uses it:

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
| `src/carnelian-binding/` | the extension module, which lets Python call the compiler |
| `src/carnelian/` | the Python package |
| `tests/compiler/`, `tests/python/` | tests of the crate and of the package |
| `tests/corpus/` | programs with what they must become, or the message they must give |
| `docs/language/` | what a program can say, and the grammar |
| `docs/internals/` | how the compiler works, and why |
| `examples/` | the language by topic, and whole programs |

## Development

```sh
cargo test
pytest
```

The install builds the extension module, so run it again after a change of the Rust source.

## License

Apache-2.0
