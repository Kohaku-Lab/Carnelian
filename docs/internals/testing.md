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
| `tests/corpus/parity/` | Python runs a `.crn` file as it is, and the Rust of it gives the same for 2,000 random cases |
| `tests/corpus/python/` | the stub, and in `test_binding.py` the extension module that Python imports |
| `tests/projects/` | whole projects as a user has them: a Cargo project, and a package that becomes a wheel |
| `tests/speed/` | how long a program takes, next to Python; run by hand |
| `tests/python/` | the installed package and its command, the parity cases, and sharing |

The corpus runs the Rust it gets. `use.rs` of a case is written by hand and calls the module as a
Rust program would; cargo builds both with every warning as an error, because a user would see those
warnings too.

A parity case makes long lists as well as short ones: Rust sorts up to 20 items in a way that keeps
equal ones in place even where it does not promise to.

## Sharing

`test_sharing.py` has programs that must be refused, and ordinary ones that must not be. A rule like that
has more cases than anybody thinks of, so `test_random_programs.py` writes functions that put lists into
lists, give them names and change them. What the compiler lets through has to do the same as in Python.
`CARNELIAN_SEED` and `CARNELIAN_COUNT` make others, and more of them; do that after every change of
`check/sharing/`.

`style.rs` and `layers.rs` have a test of their own that feeds them code which breaks each rule.
