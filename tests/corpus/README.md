# Corpus

One folder for each case; `tests/compiler/corpus.rs` runs them.

| Folder | A case holds | It proves |
|---|---|---|
| `language/` | `main.crn`, `use.rs`, `expected.rs`, `expected.txt` | the Rust it becomes, and what `use.rs` prints with it |
| `rejected/` | `main.crn`, `expected.txt` | every message, its position and the repairs offered |
| `parity/` | `main.crn`, `reference.py` | the same results as the same code in Python |

`main.crn` and `use.rs` are written by hand. `CARNELIAN_BLESS=1 cargo test` writes the expected
files; read the difference before you keep it.
