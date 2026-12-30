# Corpus

One folder for each case; `tests/compiler/corpus.rs` runs the first two, and `test_parity.py` and `test_both.py` in
`tests/python/` the others.

| Folder | A case holds | It proves |
|---|---|---|
| `language/` | `main.crn`, `use.rs`, `expected.rs`, `expected.txt` | the Rust it becomes, and what `use.rs` prints with it |
| `rejected/` | `main.crn`, `expected.txt` | every message, its position and the repairs offered |
| `parity/` | `main.crn`, `cases.py`, `use.rs` | Python runs `main.crn` as it is and gives the same results |
| `both/` | one file with a `main()` | Python prints what the Rust prints |
| `due/` | the same | a known mistake: it fails until it is repaired, and then moves to `both/` |

`main.crn`, `use.rs` and `cases.py` are written by hand. `CARNELIAN_BLESS=1 cargo test` writes the expected
files; read the difference before you keep it.
