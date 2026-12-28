# Examples

## Language

One file for each topic, in reading order. Each function shows one thing, the line above it says what, and
`main` prints what comes out. With `carnelian` installed as the [README](../README.md) says, and in the main
folder of the repository:

```sh
carnelian run examples/language/functions/functions.crn
```

`expected.txt` beside each file holds what it prints.

| Topic | What it shows |
|---|---|
| [Functions](language/functions/functions.crn) | parameters, defaults, what comes back |
| [Numbers](language/numbers/numbers.crn) | `int`, `float`, division and rounding |
| [Choices](language/choices/choices.crn) | `if`, `and` and `or`, what counts as true |
| [Loops](language/loops/loops.crn) | `for`, `while`, `range`, `enumerate`, `zip` |
| [Lists](language/lists/lists.crn) | comprehensions, slices, sorting, sums |
| [Dicts](language/dicts/dicts.crn) | looking up, counting, grouping |
| [None](language/none/none.crn) | what may not be there: `T \| None`, `is None`, `or` |
| [Texts](language/texts/texts.crn) | f-strings, taking texts apart and together |
| [Classes](language/classes/classes.crn) | fields, methods, objects in objects |
| [Changes](language/changes/changes.crn) | what a function may change: `mutable`, `take` |
| [Sharing](language/sharing/sharing.crn) | two names for one list, and `clone` |
| [Errors](language/errors/errors.crn) | `raises`, `or raise`, `or stop` |
| [Crates](language/crates/crates.crn) | using a Rust crate: `from rust.regex import Regex` |
| [Python](language/python/python.crn) | `@python`: functions, classes and errors for Python |

None, changes, sharing and errors also have a `refused.crn`, with programs that are not compiled, and a
`refused.txt` with the messages they get. `errors.crn` ends with an error on purpose, and `stopped.txt`
holds what it says then.

`crates.crn` uses the crate `regex`, which cargo loads the first time.

`python.crn` has no `main`: `use.py` beside it is the Python that uses it, as an
extension module with the name `shop`. [For Python](../docs/language/README.md#for-python) says how to
build one.

## Programs

Whole programs, from small to larger. Each folder holds a module in Carnelian, a Rust `main.rs` that uses
it, and what the program prints.

| Program | What it does | What it shows |
|---|---|---|
| [Word count](programs/word_count/) | counts words and prints a report | dicts, sorting, defaults |
| [Text table](programs/text_table/) | makes a Markdown table from text with commas | lists in lists, `zip`, names that stay inside |
| [Heat](programs/heat/) | lets heat spread over a plate | numbers, `clone`, two names for one row |
| [Timetable](programs/timetable/) | gives the talks of a day their rooms | classes, groups in a dict |
| [Inventory](programs/inventory/) | sells, fills up and reduces prices | methods, `mutable`, `take` |
| [Settings](programs/settings/) | reads and checks a file | errors with causes, files |
| [Calculator](programs/calculator/) | works out formulas | methods that call each other and raise errors |

To run one:

```sh
carnelian build examples/programs/word_count/word_count.crn -o examples/programs/word_count/word_count.rs
cargo run --manifest-path examples/programs/Cargo.toml --bin word_count
```

The first line writes the module, and `mod word_count;` in `main.rs` uses it. Git ignores the written file.

## Tests

`tests/python/test_examples.py` builds and runs all of them and compares with `expected.txt`. Where no
error is raised, Python runs the same `.crn` file and has to give the same.
