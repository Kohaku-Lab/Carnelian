# Examples

From small to larger. Each folder holds a module in Carnelian, a Rust program that uses it, and what
the program prints.

| Example | What it does | What it shows |
|---|---|---|
| [Word count](word_count/) | counts words and prints a report | dicts, sorting, defaults, formatted text |
| [Text table](text_table/) | makes a Markdown table from text with commas | lists in lists, `zip`, names that stay inside |
| [Heat](heat/) | lets heat spread over a plate | numbers, `clone`, two names for one row |
| [Timetable](timetable/) | gives talks their rooms | classes, groups in a dict |
| [Inventory](inventory/) | sells, fills up and reduces prices | methods, `mutable`, `take` |
| [Settings](settings/) | reads and checks a file | `raises`, `or raise`, `or stop` |
| [Calculator](calculator/) | works out formulas | methods that call each other and raise errors |

## Run one

In the main folder of the repository, with `carnelian` installed as the [README](../README.md) says:

```sh
carnelian build examples/word_count/word_count.crn -o examples/word_count/word_count.rs
cargo run --manifest-path examples/Cargo.toml --bin word_count
```

The first line writes the module, and `mod word_count;` in `main.rs` uses it. Git ignores the written file.

`tests/python/test_examples.py` builds and runs all of them and compares with `expected.txt`. Where no
error is raised, Python runs the same `.crn` file and has to give the same.
