# For Rust

To call Rust from a `.crn` file, import an existing function or type. To call Carnelian from Rust,
[add a module to a Cargo project](cargo-project.md). The [type table](types.md) shows the signatures
Rust receives.

| Page | What is there |
|---|---|
| [Rust crates](crates.md) | call a crate, add a trait, give it a function |
| [When a crate does not fit](when-stuck.md) | what to try, in order |
| [In a Cargo project](cargo-project.md) | a module in a Rust project, and Rust in a module |
| [Other languages](other-languages.md) | use one library from Node.js, a browser or a language that calls C |
| [Types at the boundary](types.md) | what Rust sees of each type |
| [Async calls](async.md) | Tokio and futures |

## How much of a crate

You can call most public functions and methods of common crates, but not all of them. Of 2,778 in fifteen crates, 1,972 (71%)
have a call that Carnelian accepts and Rust compiles:

| Crate | Can be called | |
|---|---:|---:|
| `semver` | 13 of 13 | 100% |
| `regex` | 133 of 141 | 94% |
| `clap` | 425 of 489 | 87% |
| `walkdir` | 23 of 27 | 85% |
| `url` | 49 of 58 | 84% |
| `reqwest` | 117 of 139 | 84% |
| `csv` | 105 of 130 | 81% |
| `uuid` | 78 of 103 | 76% |
| `chrono` | 253 of 345 | 73% |
| `serde_json` | 81 of 112 | 72% |
| `tokio` | 567 of 791 | 72% |
| `rand` | 13 of 28 | 46% |
| `itertools` | 33 of 80 | 41% |
| `rayon` | 7 of 22 | 32% |
| `ndarray` | 75 of 300 | 25% |

Counted on 2027-01-01 with Carnelian 0.0.1 (`43feff51`) and Rust 1.101.0 on Windows. It counts calls that compile, not programs
that run, and a function counts when one kind of argument works. Crates with unusual trait bounds in their signatures, such as
`ndarray`, `rayon` and `itertools`, work least.

Whole programs with web servers, SQLite, parallel search and TCP are in [`tests/projects/`](../../tests/projects/): [an echo server](../../tests/projects/two_client_echo/main.crn), for example.

[When a crate does not fit](when-stuck.md) says what to do.
