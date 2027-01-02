# Limits

What Carnelian cannot do yet, and what to do instead. The compiler refuses what is not there. It does not guess.

## Maturity

- There is no release. Syntax and names still change, and a program of today may need edits tomorrow.
- The tests run on Windows, Linux and macOS.
- Nothing is on PyPI, crates.io or the VS Code Marketplace. You build it from source.
- A program is compiled by Rust before it runs. The first build of a project can take minutes, as crates are compiled, too.
- There is no debugger for `.crn` files. When a program stops, it names the line and the calls that led there.

Sometimes the check finds nothing wrong, and the Rust does not compile. The command then says that this can be a mistake
of Carnelian. Please [report it](../../CONTRIBUTING.md#report-a-problem).

## The language

| Not there | Instead |
|---|---|
| importing Python packages | let Python call a Carnelian module, or use a [Rust crate](../rust/crates.md) |
| `eval`, changing a class at run time, attributes that are made up as you go | a dict, or an enum |
| `global`, `nonlocal` | return the value, or keep it in an object |
| `for ... else`, `while ... else` | a function with a `return` in the loop |
| more than one parent class | one parent, and any number of [traits](../language/abstractions.md#traits) |
| a generic class with a parent or a trait | a generic class of its own, or a trait on ordinary classes |
| a generic class that holds itself with a larger type, such as a `Node[list[T]]` in `Node[T]` | `Node[T]` |
| `==` on a class with an `own` field of a subclass that takes its `__eq__` from the parent | a field without `own`, or an `__eq__` in the outer class |
| an inner function with its own `[T]` or an `own` parameter | put the function beside the outer one |
| an `async def` that calls itself, is stored, or has a decorator | a loop, or a list of the work that is left |
| tuples of more than eight values | a class |
| time zones by name | a fixed offset in [`std.datetime`](../library/time.md#stddatetime), or a crate |

If a constant cannot be computed again or copied to another thread, reading it on a second thread stops the program;
use a function that makes a fresh value for each thread instead.

## Python

| Python cannot… | Instead |
|---|---|
| pass a function to Carnelian | let Carnelian return a list, and loop over it in Python |
| get a subclass | export the parent alone, or a class that has one as a field |
| get a generic function or class, or an `any Shape` | export a function for one type |
| get an iterator | return `list(...)` |
| call an `async def` | export an ordinary function |
| pass an array to a method | export a function that takes it |
| see a change of a list, a dict or a set that may be `None`, as in `mutable xs: list[int] \| None` | return the changed one |
| get an exported error with an `own` object as a field | leave out `own` there |
| call the methods of an error, except for its `__str__` | give the error fields |
| change what `str(error)` gives: it is made when the error is raised | raise another one |
| see the parameters of an exported error with `inspect.signature` or `help`: it says `(*args, **named)` | look in the `.pyi` file |
| get the class of a `__cause__` from a file that is built alone by `carnelian build`, or from a folder that your `lib.rs` includes by itself: it may be an `Exception` with the same text | define both errors in one file |

[For Python](../python/README.md) says what works.

## Very deep values

An enum can hold values of its own kind, as a tree does. Python can have 1,000 of them inside of each other, with the innermost
one counted. From the 1,001st on it gets a `RecursionError`. Keep a deeper tree in Carnelian, and return what Python needs of it.

Carnelian itself has no such limit, and neither has an enum that holds its own kind in a shared `list`. But to compare or free a
value takes stack for each level, as in Rust. Past about 14,000 levels on Windows, and 85,000 on Linux, the program can crash.
For something that deep, keep the parts in one list, and let them name each other by their index.

Errors can be deep, too, when each one is raised `from` the one before. To free them takes stack for each one: past about 24,000
of them on Windows the program can crash. Raise a new error without `from` in a loop that goes on that long.

## Rust crates

**Expect to work around something when you use a crate for the first time.** We wrote three sets of five small programs, with crates
that we had not tried before. At first none of the fifteen compiled. Today all of them run: eleven as they were written, because
Carnelian learned what they needed, and four with a line or two written in another way. A crate that nobody has tried yet
may be where those fifteen began.

- A macro such as `json!` cannot be called. `@derive(...)` works.
- Some signatures cannot be written in Carnelian, such as those with unusual bounds. The message names the reason.
- A value that borrows from another one, such as a `regex::Match`, cannot be stored or returned.
- `clone(x)` on a crate value uses Rust's `Clone`. A copy of a handle can still point to the same data.
  Cloning a list, tuple, record or optional value needs a deep copy of its contents. Rust's `Clone` alone
  does not provide that. Make the new values explicitly if the crate does not provide `Apart`.

Of 2,778 public functions and methods in fifteen common crates, 1,972 (71%) have at least one call that compiles. That does not
mean that they take every type that Rust lets them take. [Each crate by itself](../rust/README.md#how-much-of-a-crate).

[When a crate does not fit](../rust/when-stuck.md) shows the ways around.

In a project of Cargo, where one file uses two folders, `lib.rs` has to include both. With only one of them it may not compile.

## Threads

A `together` comprehension cannot capture a local container or object from outside the comprehension.
Pass the numbers or text that each call needs, or use a [`together:` block](../language/async.md#independent-calls)
for a fixed number of calls that borrow plain data. Independent [workers](../rust/async.md) can share a local
list or record for reading when its contents are safe to send.

## WebAssembly

`carnelian wasm hello.crn --target wasm32-wasip1` builds a program that prints, for a WASI host. Run
`rustup target add wasm32-wasip1` once before. The host supplies the clock and grants access to directories.

The default target is `wasm32-unknown-unknown`, which `rustup target add wasm32-unknown-unknown` installs. It has no console and no
files, and reading a clock can stop the program. `together` without `await` needs threads, and the network needs a
system, so neither works there.
