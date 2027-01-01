# Testing

| Where | It proves |
|---|---|
| `src/carnelian-rust/<module>/tests.rs` | the rules of one stage |
| `tests/corpus/` | whole programs: the Rust, what it does, and each message |
| `tests/compiler/grammar/` | the parser reads a program for each choice in `docs/language/grammar.md` |
| `tests/compiler/layers.rs` | no stage uses one above it |
| `tests/compiler/style.rs` | files and functions keep the rules of `CLAUDE.md` |
| `tests/corpus/steps/` | `NAME.txt` has the steps of `NAME.crn`, and Python prints the same as the Rust |
| `tests/corpus/steps/refused/` | each line that says `# wrong` is refused, and no other |
| `tests/corpus/explain/`, `tests/corpus/layout/` | what `carnelian explain` says, and what `carnelian format` makes |
| `tests/corpus/both/` | Python and the Rust of a program print the same |
| `tests/corpus/parity/` | Python runs a `.crn` file as it is, and the Rust of it gives the same for every line of its `cases.py` |
| `tests/corpus/python/` | the stub, and in `test_binding.py` the extension module that Python imports |
| `tests/syntax/verdicts.json` | each form of the syntax of Python 3.13 is taken and prints the same, or is refused for the reason that stands there |
| `tests/projects/` | whole projects as a user has them: a Cargo project, and a package that becomes a wheel. `karyo` has three parts of a crate in use: two with the tests of that crate, and one whose bytes are compared with those of the version in Rust. In `own_rust` both languages use the types of the other. `own_python` has a class in one file and what owns its objects in another, for Python |
| `tests/speed/` | how long a program takes, next to Python; run by hand |
| `tests/python/` | the installed package and its command, the parity cases, and sharing |

The corpus runs the Rust it gets. `use.rs` of a case is written by hand and calls the module as a
Rust program would; cargo builds both with every warning as an error, because a user would see those
warnings too.

A parity case makes long lists as well as short ones: Rust sorts up to 20 items in a way that keeps
equal ones in place even where it does not promise to.

## Objects with several names

This is where a wrong guess prints a wrong result and nothing else tells. `test_sharing.py` has programs in which two names
lead to one object, and compares what they print with Python. A program that differed, or that was refused by mistake, becomes one more of them.

`contracts/tests.rs` finds a method without a row. A row that says something wrong is only found by a program that runs. So a
row with `moves`, `runs` or `Gives::Pointer` needs one: something that has a name while the list moves, a class with an
`__eq__` of its own, a second name for what comes out.

`CARNELIAN_PLAIN=all` leaves out every nicer way of [`form`](form.md). A program that is right with it and wrong without it has
its mistake there. One that is wrong with both has it in the check, `steps`, `homes`, `contracts` or `form/plain`.

## How much is tested

Each feature has a test for what it does and one for what it refuses. Where several things meet, the test goes through their
combinations one by one. Nothing is random: what fails today fails tomorrow.

`cargo test` takes some minutes, and is for every commit. `pytest` builds and imports what Python gets. All that its tests build lies in one
folder for temporary files, `carnelian-tests`, so that a crate such as PyO3 is built once. With `pytest -n` each
process builds in a folder of its own, and all of them share what the compiler found out about crates.

`style.rs` and `layers.rs` have a test of their own that feeds them code which breaks each rule.
