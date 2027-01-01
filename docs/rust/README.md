# For Rust

To call Rust from a `.crn` file, import an existing function or type. To call Carnelian from Rust,
[add a module to a Cargo project](cargo-project.md). The [type table](types.md) shows the signatures
Rust receives.

| Page | What is there |
|---|---|
| [Rust crates](crates.md) | call a crate, add a trait, give it a function |
| [When a crate does not fit](when-stuck.md) | what to try, in order |
| [In a Cargo project](cargo-project.md) | a module in a Rust project, and Rust in a module |
| [Types at the boundary](types.md) | what Rust sees of each type |
| [Async calls](async.md) | Tokio and futures |

## How much of a crate

You can call most public functions and methods of common crates, but not all of them. Crates with unusual trait bounds in
their signatures, such as `ndarray`, `rayon` and `itertools`, work least. Whole programs with web servers, SQLite, parallel search and
TCP are in [`tests/projects/`](../../tests/projects/): [an echo server](../../tests/projects/two_client_echo/main.crn), for example.

[When a crate does not fit](when-stuck.md) says what to do.
