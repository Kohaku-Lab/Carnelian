# One log query, three ways to use it

[matcher.crn](src/matcher.crn) searches [logs.txt](logs.txt). `tmout` matches the letters
in **t**i**m**e**out** in order. `level=warn` and `service=db` select entries; `regex=...`
requires a nonempty match. Each result includes character spans and a score. Both callers
print the JSON made by `to_json`.

In this folder, with Rust, Carnelian and an active Python 3.10+ virtual environment:

```sh
cargo fetch --locked
cargo run --quiet
cargo run --quiet -- level=warn service=db
cargo test
```

[build.rs](build.rs) compiles the module for [Rust](src/main.rs). To build the
[Python package](python/three_worlds/) in your environment, use maturin. Compare
the first result with `cargo run --quiet`. The last query shows the `regex` crate's
error as the cause of `QueryError`.

```sh
uv pip install maturin
maturin develop
python -X utf8 demo.py
```

## Eject in a copy

In a temporary copy of the repository, go to `examples/showcases/three_worlds`
again. Ejection changes that project in place:

```sh
carnelian eject
cargo test
cargo run --quiet
```

Read `src/matcher.rs` in the copy. Cargo now builds the generated Rust without the
Carnelian compiler. `carnelian-std` remains a dependency for ordered dictionaries.
