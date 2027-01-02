<h1 align="center"><img src="docs/pictures/mark.svg" width="44" align="center" alt=""> Carnelian</h1>

<p align="center"><b>Reads like Python, compiles to Rust.</b><br>A statically typed language that lives in a Rust project or a Python one.</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-1b6b5a?labelColor=4a4038" alt="License: Apache 2.0"></a>
  <a href="docs/rust/README.md"><img src="https://img.shields.io/badge/compiles_to-Rust-966200?labelColor=4a4038" alt="Compiles to Rust"></a>
  <a href="docs/python/README.md"><img src="https://img.shields.io/badge/Python-3.11%2B-0f52ba?labelColor=4a4038" alt="Python 3.11 or later"></a>
</p>

```python
from std.math import hypot

GRAVITY = 39.478  # in suns, years and distances from the sun to the earth


class Body:
    mass: float
    x: float
    y: float
    speed_x: float
    speed_y: float


def advance(mutable bodies: list[Body], time: float):
    for one in bodies:
        for other in bodies:
            if one is not other:
                x, y = other.x - one.x, other.y - one.y
                pull = GRAVITY * other.mass / hypot(x, y) ** 3 * time
                one.speed_x += x * pull
                one.speed_y += y * pull

    for one in bodies:
        one.x += one.speed_x * time
        one.y += one.speed_y * time


def main():
    sun = Body(1.0, 0.0, 0.0, 0.0, 0.0)
    earth = Body(0.000003, 1.0, 0.0, 0.0, 6.283)
    jupiter = Body(0.00095, 5.2, 0.0, 0.0, 2.755)
    bodies = [sun, earth, jupiter]

    for day in range(1, 366):
        for _ in range(1000):
            advance(bodies, 1 / 365_000)
        if day % 73 == 0:
            print(f"day {day:3}: the earth is at {earth.x:5.2f}, {earth.y:5.2f}")
```

```console
$ carnelian run orbits.crn
day  73: the earth is at  0.31,  0.95
day 146: the earth is at -0.81,  0.59
day 219: the earth is at -0.81, -0.59
day 292: the earth is at  0.31, -0.95
day 365: the earth is at  1.00,  0.00
```

**If you know Python**, you can read this already. The one new word is `mutable`: a function says when it changes what it is
given. Types are checked before the program runs. You can import a `.crn` file from Python like any other module.

**If you know Rust**, look at `one` and `other`: they come from the same list, and one of them changes while the other is
read. You write that as it is, with no index, cell or lifetime. A `.crn` file is a module in your Cargo project, and it can
call many crates without a binding.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/pictures/one-module-tall-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/pictures/one-module-tall-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/one-module-dark.svg">
  <img src="docs/pictures/one-module-light.svg" width="100%" alt="One .crn file uses Rust crates, the standard library and your own Rust. It becomes a program, a Rust crate, a Python module or WebAssembly.">
</picture>
</p>

## Is it for you?

**Status: early.** The language still changes, and there is no release yet. The tests run on Windows,
Linux and macOS.

It fits when you

- want the speed and the crates of Rust for code that people who write Python can read and change
- have a Rust project, and parts of it change often
- have a slow module in a Python project
- let an AI write code that you want to read, and want checked before it runs

It does not fit when you

- need something stable today
- want to run a whole Python program as it is, or to import Python packages from it: Carnelian is a language of its own. Single
  functions [can stay in Python](#one-function-of-a-python-file)
- need control over every allocation. Then write Rust, and call it from Carnelian

[What it cannot do yet](docs/start/limits.md) is a page of its own.

## Install

Carnelian is not on PyPI or crates.io yet, so you build it from source. You need
[Rust](https://rustup.rs) 1.97 or later and Python 3.11 or later.

```sh
git clone https://github.com/Kohaku-Lab/Carnelian
cd Carnelian
python -m venv .venv           # or python3
source .venv/bin/activate      # on Windows: .venv\Scripts\activate
pip install .
```

[Install](docs/start/install.md) has more, such as what Windows needs.

Save the program above as `orbits.crn` and run it with `carnelian run orbits.crn`. The first run also compiles what the
program needs, so it takes longer than the next ones. [Your first program](docs/start/first-program.md) goes on from here.

## One module for Rust and Python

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

`Regex` is [the crate](https://crates.io/crates/regex). Let this be `shop.log`:

```log
09:00 login ann
09:02 paid ann 12.50
-- a new day --
09:05 paid bo 30
09:07 login cid
09:12 paid ann 5
```

**Rust** sees functions, an `enum` and a `Result`:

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

**Python** gets the same module, because of the `export` line. An error becomes an exception:

```py
from shop import BadLine, best_customers, read_log

try:
    events = read_log("shop.log")
    print(best_customers(events, limit=2))  # ['bo spent 30.00', 'ann spent 17.50']
except BadLine as error:
    print(f"line {error.number} makes no sense")
```

**JavaScript and C** can call it, too, through a small Rust wrapper that you write. For Node.js or a browser it takes a few
lines, and an error arrives as an `Error` with its message. The wrappers are
[explained with complete examples](docs/rust/other-languages.md).

[In a Cargo project](docs/rust/cargo-project.md) · [For Python](docs/python/README.md)

## One function of a Python file

A slow calculation does not have to move to a `.crn` file. Put `@carnelian.compile` above it:

```py
import carnelian


@carnelian.compile
def count_primes(limit: int) -> int:
    found = 0
    for n in range(2, limit):
        if all(n % d != 0 for d in range(2, int(n**0.5) + 1)):
            found += 1
    return found


print(count_primes(1000))  # 168
```

The function runs in Python while it is compiled in the background, and the result is kept for the next start. What cannot be
compiled, or could give another answer than Python, stays in Python, and `count_primes.compile_info()` says why.

Of twelve calculations that we measured, eight ran 4 to 34 times as fast, two nearly twice as fast, and two stay in Python. It
pays off when the loop is inside the function. [When to use it, and what it costs](docs/python/compile.md)

## Rust crates

`from rust.` reads what a crate offers from the crate itself, and the compiler checks each call against it. You can add
methods, too:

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

Most functions of common crates work, but not all of them: expect to work around something when you use a crate for the first
time. [When a crate does not fit](docs/rust/when-stuck.md) says how. [Rust crates](docs/rust/crates.md) has more examples.

## How it works

The compiler first finds out what a program means, without thinking of Rust. Only then it decides who holds each object, and
writes the Rust for it.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/pictures/compiler-tall-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/pictures/compiler-tall-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/compiler-dark.svg">
  <img src="docs/pictures/compiler-light.svg" width="100%" alt="The compiler in two levels. Your program and Rust crates go into carnelian, which writes Rust for cargo. Inside are six stages, syntax, check, steps, homes, form and backend, with their parts and the tables they read. carnelian check ends after homes.">
</picture>
</p>

One loop, as each stage sees it:

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/pictures/function-tall-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/pictures/function-tall-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/function-dark.svg">
  <img src="docs/pictures/function-light.svg" width="100%" alt="One loop as each stage sees it: a tree, the same tree with types, a circle of steps, pointers to players, 21 lines of Rust that become 6, and a .rs and a .pyi file.">
</picture>
</p>

Inside of a function the steps are the IR of the compiler, for its own use. Each line is taken apart into steps, and these
become Rust again:

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/pictures/ir-tall-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/pictures/ir-tall-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/ir-dark.svg">
  <img src="docs/pictures/ir-light.svg" width="100%" alt="The function heal as a program, as IR and as Rust, with ribbons between them. The line of the for loop becomes twelve steps and one line of Rust again, and one.hp += 5 becomes four steps and two lines.">
</picture>
</p>

`carnelian steps FILE.crn` prints them for a program of yours, as `python -m dis` does with bytecode.
[Inside the compiler](docs/internals/README.md) goes on from here.

## The Rust it becomes

A longer function, with nothing but its types written down:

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

`carnelian build` shows the Rust:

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

Without `view` or `own` a list is shared, as in Python: every name for it sees the changes. `UserRef` is a pointer to a
`User`, which is a plain `struct`.

Where it has to be fast, or where Rust calls it, change the first line. `view` borrows the list, and `own` gives the result
away. The lines below stay as they are:

```python
def top_names(users: view list[User], limit: int = 10) -> own list[str]:
```

```rust
pub fn top_names(users: &[UserRef], limit: i64) -> Vec<String> {
```

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/pictures/held-tall-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/pictures/held-tall-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/held-dark.svg">
  <img src="docs/pictures/held-light.svg" width="100%" alt="Without a word, two names lead to the same object. With view, a function borrows it until it returns. With own, it moves to the function, and the first name has nothing left.">
</picture>
</p>

`crn` is a small module at the end of the same file, with the helpers that this file needs.
`crn::Shared<T>` is its short name for `Rc<RefCell<T>>`. Dicts, sets and some other types
come from a small crate, `carnelian-std`, and an `async` program uses Tokio. There is no interpreter and no garbage
collector. `carnelian eject` leaves you with the Rust alone.

## Mistakes are found early

Where a program could do something that its reader does not expect, it does not compile. The message offers a repair:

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

A function also has to say when it changes what it is given, and which errors it can raise.
[Coming from Python](docs/start/from-python.md#what-does-not-compile) shows both.

## Different from Python

- A parameter is read-only unless it says `mutable`.
- A function that can fail says `raise` in its first line, and a call of it says what happens then: `fallback`, `or raise`,
  `or stop`, or a `try` around it.
- An `int` has 64 bits. A result that does not fit stops the program and names the line. `bigint` has no limit, and a project
  can make it the meaning of `int`.
- Every value has a type, and a name keeps its type.
- Python packages cannot be imported. Python imports Carnelian, not the other way round.

[Coming from Python](docs/start/from-python.md) has the whole list.

## Speed

| | Python 3.13 | Carnelian |
|---|---:|---:|
| find the closest two of 3,000 places | 835 ms | 23 ms |
| read, parse and rank 180,000 lines of `shop.log` | 136 ms | 51 ms |
| write 10,000 rows into SQLite, one by one | 7.8 ms | 8.8 ms |

Loops over numbers and objects gain most. Work that Python hands to C gains little or nothing.
[How it was measured](docs/speed.md), and how to do it again.

## For AI agents

An AI knows Python and Rust, but not Carnelian. **Give it [this page](docs/agents.md)**, which has what it would get wrong. It takes
about 8,500 tokens.

We tested that with ten tasks. Nine AI agents read the page, and could not compile or run anything. Of their 90 first drafts, 77
compiled and gave the right output for every case: 25, 23 and 29 of 30 in three rounds. We repaired the page and the compiler between
the rounds. In Python and Rust, which it knows well, one of the models solved all ten.

In the same ten tasks, that model needed 9% to 23% fewer tokens for Carnelian than for Rust.
[The tasks, all answers and how they were marked](exams/README.md).

## Where to go on

- [Documentation](docs/README.md): start here, for Python, for Rust, the language and the standard library
- [Examples](examples/README.md): one file for each topic, whole programs, and games and pictures
- [VS Code extension](editors/vscode/README.md): mistakes while you write, completion, formatting
- [Contributing](CONTRIBUTING.md), and [how to report a problem](CONTRIBUTING.md#report-a-problem)

Licensed under [Apache-2.0](LICENSE).
