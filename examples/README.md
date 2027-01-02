# Examples

## Language

One file for each topic, in reading order. Each function shows one thing, the line above it says what, and
`main` prints what comes out. With `carnelian` [installed](../docs/start/install.md), and in the main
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
| [Independent calls](language/together/together.crn) | `together` blocks and comprehensions |
| [Texts](language/texts/texts.crn) | f-strings, taking texts apart and together |
| [Templates](language/templates/templates.crn) | escape values in HTML without escaping the tags |
| [Iterators](language/iterators/iterators.crn) | yield one song at a time from a playlist |
| [Lists](language/lists/lists.crn) | comprehensions, slices, sorting, sums |
| [Tuples](language/tuples/tuples.crn) | several values at once, and names for their parts |
| [Dicts](language/dicts/dicts.crn) | looking up, counting, grouping |
| [Sets](language/sets/sets.crn) | what is there or not, and what two have in common |
| [None](language/none/none.crn) | what may not be there: `T \| None`, `is None`, `or` |
| [Classes](language/classes/classes.crn) | fields, methods, objects in objects |
| [Matching](language/matching/matching.crn) | `match` with values, lists, names and conditions |
| [Enums](language/enums/enums.crn) | values that are one of several kinds |
| [Changes](language/changes/changes.crn) | what a function may change: `mutable`, `own` |
| [Sharing](language/sharing/sharing.crn) | two names for one list, and `clone` |
| [Lambdas](language/lambdas/lambdas.crn) | functions that are given to functions: `lambda`, `def` inside, `(T) -> bool` |
| [Generics](language/generics/generics.crn) | functions and classes for any type: `[T]`, `[T: Ordered]` |
| [Errors](language/errors/errors.crn) | `raise`, `or raise`, `or stop` |
| [Retry](language/retry/retry.crn) | a function that can fail, and a decorator that tries again |
| [Trying](language/trying/trying.crn) | `try`, `except`, `else`, `finally` |
| [Traits](language/traits/traits.crn) | what different types can do in the same way: `trait`, `struct`, `implement`, `any` |
| [Extending](language/extending/extending.crn) | methods for types that were there before, such as `int` |
| [Inheritance](language/inheritance/inheritance.crn) | classes that are a kind of another: `super()`, `__init__` |
| [Operators](language/operators/operators.crn) | methods that the language calls: `__add__`, `__lt__`, `__len__` |
| [Opening](language/opening/opening.crn) | `with open(path) as file:`: files, read and written line by line |
| [Resources](language/resources/resources.crn) | `with`: what has to end, however its lines are left |
| [Closing](language/closing/closing.crn) | `__exit__`: commit on success and roll back on failure |
| [Constants](language/constants/constants.crn) | names for values and types, `assert` |
| [Files](language/files/files.crn) | a program of several files |
| [Library](language/library/library.crn) | the standard library: `from std.json import parse`, and other modules |
| [Bytes](language/bytes/bytes.crn) | `bytes`, bits, and small numbers such as `u8` |
| [Crates](language/crates/crates.crn) | using a Rust crate: `from rust.regex import Regex` |
| [Standard](language/standard/standard.crn) | Rust's standard library: files, writers, time, `HashMap` |
| [Python](language/python/python.crn) | `export ... to python`: functions, classes and errors for Python |

Many topics also have a `refused.crn`, with programs that are not compiled, and a `refused.txt` with the messages
they get. `errors.crn` ends with an error on purpose, and `stopped.txt`
holds what it says then.

`crates.crn` uses the crate `regex`, which cargo loads the first time.

`python.crn` has no `main`: `use.py` beside it is the Python that uses it, as an
extension module with the name `shop`. [For Python](../docs/python/README.md) says how to
build one.

`files.crn` takes names from `shapes.crn` beside it and from `text/boxes.crn`. `carnelian run` finds them.

## Programs

These are Carnelian alone, in several files. The function `main()` in `main.crn` begins:

| Program | What it does | What it shows |
|---|---|---|
| [JSON](programs/json/) | reads JSON, looks into it, and writes it again | an enum that holds itself, methods that call each other |
| [Tasks](programs/tasks/) | understands typed lines and keeps a list of things to do | `match` on lists, errors of several files |
| [Maze](programs/maze/) | finds the shortest way through a maze, for one who swims and one who does not | a generic search, functions that are given to it, a trait |
| [Ledger](programs/ledger/) | keeps the accounts of a household, with interest and fees | an amount with `+` and `<`, kinds of accounts, `with` |
| [Journal](programs/journal/) | keeps a journal in a file, and tells what is in it | files and time of Rust, a class as a key, errors with a line |
| [Weather](programs/weather/) | reads a table of measurements, and writes a chart or JSON | the standard library, arguments, what may not be there |
| [Checks](programs/checks/) | runs due repository or release checks on a schedule and logs failures | `std.process`, `std.datetime`, `std.logging`, `std.cli` |
| [Invoices](programs/invoices/) | calculates client invoices, volume discounts, and taxes from CSV | `std.decimal`, `std.csv`, `std.seq`, `std.cli` |

```sh
carnelian run examples/programs/json/main.crn
```

The others are modules for Rust, from small to larger. Each folder holds a module in Carnelian, a Rust `main.rs`
that uses it, and what the program prints.

| Program | What it does | What it shows |
|---|---|---|
| [Word count](programs/word_count/) | counts words and prints a report | dicts, sorting, defaults |
| [Text table](programs/text_table/) | makes a Markdown table from text with commas | lists in lists, `zip`, names that stay inside |
| [Heat](programs/heat/) | lets heat spread over a plate | numbers, `clone`, two names for one row |
| [Timetable](programs/timetable/) | gives the talks of a day their rooms | classes, groups in a dict |
| [Inventory](programs/inventory/) | sells, fills up and reduces prices | methods, `mutable`, `own` |
| [Settings](programs/settings/) | reads and checks a file | errors with causes, files |
| [Calculator](programs/calculator/) | works out formulas | methods that call each other and raise errors |

To run one of these:

```sh
carnelian build examples/programs/word_count/word_count.crn -o examples/programs/word_count/word_count.rs
cargo run --manifest-path examples/programs/Cargo.toml --bin word_count
```

The first line writes the module, and `mod word_count;` in `main.rs` uses it. Git ignores the written file.

## Other languages

[One receipt module](other_languages/shop/src/shop.crn) runs in Node.js, a browser or a program that calls C.
[Build and call it](../docs/rust/other-languages.md) with the Rust wrappers in [other_languages/](other_languages/).

## Showcases

Each folder has its own instructions. Start with the first two for a terminal picture.

| Example | What to look for |
|---|---|
| [Gemstone](showcases/gemstone/) | Trace light through a spinning stone with vector operators and a recursive enum. |
| [Dual fractal](showcases/dual_fractal/) | Run one file in Python and Carnelian and compare pictures and checksums. |
| [Synthwave](showcases/synthwave/) | Mix oscillators, apply effects and write PCM samples to a WAV file. |
| [Neon Blocks](showcases/neon_blocks/) | Play a falling-block game with a synthwave soundtrack and arcade cues. |
| [Bad Apple](showcases/bad_apple/) | Render a full-length synthwave arrangement and pair it with a terminal-framed MV. |
| [CHIP-8](showcases/chip8/) | Decode and execute instructions to animate a bouncing gem. |
| [Three worlds](showcases/three_worlds/) | Search logs from Rust and Python, then eject the module to Rust. |
| [Five bugs](showcases/five_bugs/) | Compare five compiler messages with the small edits that fix the programs. |
| [Galaxy](showcases/galaxy/) | Drag a black hole through two simulations in a pygame window. |
| [Sand](showcases/sand/) | Paint materials in pygame and see how a new enum case affects motion and color. |
| [Page check](showcases/page_check/) | Check a release against a CSV of expected text and write a JSON report by team. |

## Tests

`tests/python/test_examples.py` checks the language examples and programs against `expected.txt`.
Where the file is also Python, the two runs must agree. The showcases are checked for formatting
and compiler messages without running the simulations.
