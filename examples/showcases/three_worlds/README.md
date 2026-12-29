# One File, Three Worlds

[`src/matcher.crn`](src/matcher.crn) is a small query engine for logs. The same file is a module of a Rust program, a
package for Python, and, once somebody wants to leave, plain Rust.

A query is made of words, and a line has to have all of them. Carnelian's standard `std.text.split_once` keeps delimiter parsing literal, `std.seq.frequencies` summarizes services, and `std.json.Json` gives Rust and Python the same structured output.

| Word | What it finds |
|---|---|
| `tmout` | these letters in this order, close together or not: **t**i**m**e**out** |
| `regex=\d+` | what a regular expression matches |
| `level=warn` | lines of a level; several of these mean any of them |
| `service=db` | lines of a service, in the same way |

Each result has a score and the spans that were found, counted in characters. The best comes first.

## All three at once

It needs cargo and Python 3.10 or later, and nothing else has to be installed. From the main folder of the
repository:

```sh
python3 examples/showcases/three_worlds/showcase.py
```

It runs everything below, and stops at the first thing that is not as it should be. The rest of this page is typed in
this folder, where `.cargo/config.toml` sends what cargo makes to the `target` of the repository:

```sh
cd examples/showcases/three_worlds
```

## World 1: Rust

`from std.text`, `std.seq`, and `std.json` are compiled into the module alongside `from rust.regex import Regex`, without any installed Carnelian runtime. `to_json(results)` is shared by Rust and Python. [`main.rs`](src/main.rs) calls the
module as it would call any other.

```console
$ cargo run --quiet
ERROR db    timeout after 3000 ms
1 of 7 lines for `tmout`
$ cargo run --quiet -- level=warn
WARN  db    slow query for alice: 812 ms
WARN  api   a client closed its connection early
2 of 7 lines for `level=warn`
```

In a terminal the levels have colors, and what was found is bold and underlined. Rust also prints the JSON returned by `to_json`. The queries go through
[`logs.txt`](logs.txt). `cargo test` runs [the tests](tests/matcher.rs).

A wrong regular expression is a `QueryError`, and what `regex` says about it is its `source()`.

## World 2: Python

What is named in `export ... to python` is there for Python, too. [`demo.py`](demo.py) takes `Level` apart with `match`, catches
`QueryError`, and finds the error of the crate in its `__cause__`.

```console
$ python3 demo.py
query('tmout')
  db    timeout after 3000 ms
query('level=warn')
  db    slow query for alice: 812 ms
  api   a client closed its connection early
query('service=api regex=[A-Z]\\S+$')
  api   alice signed in from Zürich
query('regex=(')
  QueryError: '(', because of 'error: unclosed group'
fuzzy_match: score 2, spans [(0, 1), (6, 7)]
```

[`native.py`](native.py) builds the module with `cargo build --lib --features python` and imports the library where cargo
left it. With maturin it becomes a wheel, which `demo.py` takes when it is installed:

```sh
maturin build --out ../../../target/wheels
pip install ../../../target/wheels/three_worlds-*.whl
```

Editors and type checkers read [`_rs.pyi`](python/three_worlds/_rs.pyi). After a change of `matcher.crn` it is
written again:

```sh
cargo run --manifest-path ../../../Cargo.toml -- stubs src/matcher.crn -o python/three_worlds/_rs.pyi
```

## World 3: without Carnelian

`carnelian eject` writes `src/matcher.rs`, including the used `std.text`, `std.seq`, and `std.json` modules as plain Rust. It takes Carnelian out of `Cargo.toml` and `lib.rs`, and deletes `build.rs`. The `.crn` file stays, and nothing uses it.

`showcase.py` does that in a copy, in a temporary folder. It checks that the manifest, the lock, the Rust and the stubs
no longer name Carnelian. Then it runs `cargo run`, `cargo test` and `demo.py` again, and compares what the two programs
print with the first two worlds.
