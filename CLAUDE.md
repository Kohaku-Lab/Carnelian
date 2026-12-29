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
- `src/carnelian-std/`: the crate `carnelian-std`, types that programs use where Rust has none that does the same.
- `src/carnelian-binding/`: `carnelian._rs`, a small crate of its own, so the compiler never
  knows PyO3.
- `src/carnelian/`: the Python package over it.
- `editors/vscode/`: the extension for VS Code: colors, and a client for `carnelian serve`. `npm test` in it.
- `tests/`: `compiler/` (Rust), `python/` (pytest), `corpus/` (cases), `projects/` (whole projects).

## Commands

```
uv pip install -e ".[dev]"
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --all-features
pytest
black --check src tests
ruff check src tests
```

The install builds the extension; repeat it after a change of the Rust source. The version
lives in `Cargo.toml` alone.

## Comments, docstrings and blank lines

They all say **what**. *How* and *why* live in `docs/internals/`, never in the code.

- Every file, function and type says in a sentence what it is for (`//!`, `///`, docstrings).
- A blank line stands between the steps of a function. Where a step needs a name, a short comment
  above it says what this part does.
- A field or a case gets a line only when its name does not say it.
- `tests/compiler/style.rs` finds what is not described, functions without paragraphs, and files
  and functions that are too long.

## Rust

- A module is a folder. `mod.rs` holds its documentation, its declarations and what it exports;
  the logic is in the files beside it, declared private.
- Every stage has the same parts: `declarations`, `statements`, `values`. Something new in the
  language goes into the part of the same name in each (`docs/internals/README.md`).
- How long a file is and how many files a folder holds are two limits, and `style.rs` checks each.
  A file with a second subject becomes a folder of its name. A folder that fills up gets folders
  by subject; never `utils` or `misc`, and never a file before there is something in it.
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
- Docs say what is there, not how it came to be.
- What changes the grammar changes `docs/language/grammar.md`; a test makes programs from it.
- Code, comments and docs are in English.
- Do not commit unless asked.
