# Testing

| Where | It proves |
|---|---|
| `src/carnelian-rust/<module>/tests.rs` | the rules of one stage |
| `tests/corpus/` | whole programs: the Rust, what it does, and each message |
| `tests/compiler/grammar.rs` | the parser reads what `docs/language/grammar.md` makes |
| `tests/compiler/layers.rs` | no stage uses one above it |
| `tests/compiler/style.rs` | files and functions keep the rules of `CLAUDE.md` |
| `tests/corpus/parity/` | Python runs a `.crn` file as it is, and the Rust of it gives the same for 2,000 random cases |
| `tests/python/` | the installed package and its command, and the parity cases |

The corpus runs the Rust it gets. `use.rs` of a case is written by hand and calls the module as a
Rust program would; rustc builds both with every warning as an error, because a user would see those
warnings too.

A parity case makes long lists as well as short ones: Rust sorts up to 20 items in a way that keeps
equal ones in place even where it does not promise to.

`style.rs` and `layers.rs` have a test of their own that feeds them code which breaks each rule.
