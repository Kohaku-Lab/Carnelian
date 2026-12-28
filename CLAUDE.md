# Carnelian: repo notes

A statically typed language that reads like Python and compiles to Rust. Rust and Python are both
first-class: a module works from either side.

`plans/design.md` (local, gitignored) holds the philosophy, the syntax table, the boundary types,
the architecture and the roadmap. Read it before changing the language.

## The first principle

Someone who does not know the rules of the language can still read what a program does. At most
they ask why a word is there; they never misread the logic. Writing needs the rules, reading does
not.

- Python's form where the meaning is the same; a new, whole word where it is not.
- What the compiler can work out is not written. What changes the reader's judgement is.
- An edge case is a compile error that offers its repair, and the repair is a word or two.
- Decide from these. Ask only when the engineering and the principles disagree.

## Layout

- `src/carnelian-rust/`: the compiler. `lib.rs` lists the modules from the bottom to the top; one
  may use only those before it.
- `src/carnelian-binding/`: `carnelian._rs`, a small crate of its own, so the compiler never
  knows PyO3.
- `src/carnelian/`: the Python package over it.
- `tests/`: `compiler/` (Rust), `python/` (pytest), `corpus/` (cases), `projects/` (whole projects).

## Commands

```
uv pip install -e ".[dev]"
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test
pytest
black --check src tests
ruff check src tests
```

The install builds the extension; repeat it after a change of the Rust source. The version
lives in `Cargo.toml` alone.

## Rust

- A module is a folder. `mod.rs` holds its documentation, its declarations and what it exports;
  the logic is in the files beside it, declared private.
- Unit tests are in `<module>/tests.rs`.
- A new crate only for other dependencies or another product; otherwise a module.
- One path for each `use crate::...`; `tests/compiler/layers.rs` reads them.
- The compiler does not panic on input. What is wrong with a program is a diagnostic.

## Python

- No imports inside functions. black and ruff, line length 100.
- `_rs.pyi` declares exactly what the extension exports; a test compares them.

## Tests and text

- Behaviour asserts, and a failing program beside every rule. A check that cannot fail on a broken
  compiler is not a check.
- Comments and docs say what is there, not how it came to be.
- Code, comments and docs are in English.
- Do not commit unless asked.
