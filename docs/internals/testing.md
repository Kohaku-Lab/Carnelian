# Testing

| Where | It proves |
|---|---|
| `src/carnelian-rust/<module>/tests.rs` | the rules of one stage |
| `tests/corpus/` | whole programs: the Rust, what it does, and each message |
| `tests/compiler/grammar/` | the parser reads a program for each choice in `docs/language/grammar.md` |
| `tests/compiler/layers.rs` | no stage uses one above it |
| `tests/compiler/style.rs` | files and functions keep the rules of `CLAUDE.md` |
| `tests/corpus/explain/`, `tests/corpus/layout/` | what `carnelian explain` says, and what `carnelian format` makes |
| `tests/corpus/both/` | Python and the Rust of a program print the same |
| `tests/corpus/parity/` | Python runs a `.crn` file as it is, and the Rust of it gives the same for every line of its `cases.py` |
| `tests/corpus/python/` | the stub, and in `test_binding.py` the extension module that Python imports |
| `tests/projects/` | whole projects as a user has them: a Cargo project, and a package that becomes a wheel. `karyo` has three parts of a crate in use: two with the tests of that crate, and one whose bytes are compared with those of the version in Rust. In `own_rust` both languages use the types of the other |
| `tests/speed/` | how long a program takes, next to Python; run by hand |
| `tests/python/` | the installed package and its command, the parity cases, and sharing |

The corpus runs the Rust it gets. `use.rs` of a case is written by hand and calls the module as a
Rust program would; cargo builds both with every warning as an error, because a user would see those
warnings too.

A parity case makes long lists as well as short ones: Rust sorts up to 20 items in a way that keeps
equal ones in place even where it does not promise to.

## Sharing

`test_sharing.py` has programs that must be refused, and ordinary ones that must not be. A program that was let through or refused by
mistake becomes one more of them.

## How much is tested

Each feature has a test for what it does and one for what it refuses. Where several things meet, the test goes through their
combinations one by one. Nothing is random: what fails today fails tomorrow.

`cargo test` takes half a minute, and is for every commit. `pytest` builds and imports what Python gets. All that its tests build lies in one
folder for temporary files, `carnelian-tests`, so that a crate such as PyO3 is built once.

`style.rs` and `layers.rs` have a test of their own that feeds them code which breaks each rule.
