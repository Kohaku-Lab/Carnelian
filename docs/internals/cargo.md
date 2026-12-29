# With cargo

## One file for a folder

`carnelian::build` writes one file for each folder, with a `pub mod` for each `.crn` file in it. Rust cannot
declare a module whose file is in `OUT_DIR`, so the user takes the file in with `include!`. One line for a folder
is less than one for each module, and a new `.crn` file needs no line at all.

The build script asks cargo to run again when anything in the folder changes. What it writes is only
written when it is different, because cargo builds again whatever is newer.

## Standard library modules

`src/carnelian-rust/build.rs` finds every `.crn` file below `src/carnelian-rust/stdlib/` (skipping
`stdlib/tests/`) and generates the embedded table for `stdlib/registry.rs`. Adding a file such as
`stdlib/encoding/base64.crn` makes it available automatically as `from std.encoding.base64 import ...`
without editing any Rust file. Inside the library, relative paths stay in the library. Neither kind of
import looks for a file in the project.

The checker passes on the library modules a file needs along with its exports. The Rust of a single
file includes them under `__crn_std`. When several files are built together, the first file that
uses a module defines it and the others refer to it. A class therefore has one Rust type throughout
the program. The same rule applies when the project leaves Carnelian.

## Optional crates

A module that needs a crate gives it an optional feature in `src/carnelian-std/Cargo.toml`, and a Rust module of
that feature's name. Its `rust:` body calls the module by its path, such as `carnelian_std::random::os_random(count)`.
The first lowercase name after `carnelian_std::` asks for the feature. `Dict` and `Set` need no feature. Write the
path directly, not through an alias or a grouped `use`.

`cargo/library/` collects these paths from the Rust of all the files, including the library modules that they use.
`Texts` of the lexer skips texts and comments. For `run` and Python imports the dependency goes into the temporary
project, whose manifest is part of its cache key. For `build` and `eject`, only when the crate is needed, cargo is
asked what the project has even with all its features on. This includes dependencies that are optional, renamed or
inherited. When cargo cannot tell, rustc has the last word. The runtime dependency stays after `eject`.

For `carnelian run` and Python imports, `cargo/running/library.rs` selects the `hash` feature of
`carnelian-std` when the generated Rust calls `carnelian_std::hash::` functions. This keeps RustCrypto
out of builds that use the crate only for dicts and sets. A Cargo project selects the feature in its own manifest.

Without optimization, Grøstl, Kupyna, Streebog and Whirlpool can take seconds to hash a megabyte.
For programs that use `std.hash`, `carnelian run` builds those four crates at optimization level 2.
The rest of the program keeps its usual development profile. Python imports already use release builds.

## Back to the line of the program

Each line of Rust knows the part of the `.crn` file that it comes from (`Rust::origins`). These stand in a file
beside the Rust, `carnelian.map`. `carnelian cargo ...` asks cargo for JSON, looks up the first place that a
message names, and shows it as one of our own.

A line below `rust:` is the same in both files, so the column is exact (`exact`). For any other line the whole
line of the program is marked. A message about Rust that no `.crn` file made stays as rustc wrote it.

Behind the message that the build is over comes what the program writes. That goes on byte by byte, whatever it is.

## Leaving

`carnelian eject` works out every change first and writes only when all of them can be done (`cargo/eject/`). Rust that
stands alone (`Module::stands_alone`) differs from other Rust in what it says about lines: the helpers get no number of
a line. They have `#[track_caller]` instead, and Rust names the line that called them.

The comments of the program come along (`backend/rust/comments.rs`). A comment stands above the first line of Rust that
comes from the line below it. At the end of a declaration it stands below the last line of it.

The files are changed as text, because a manifest and a `build.rs` are the user's, with comments and an order of their
own. What does not look as expected is refused with a reason.

## Texts in Rust

The lines below `rust:` lose the space that all of them have, and get that of the Rust around them. A line that begins
inside of a text of Rust keeps every space, because the program would say something else without it. So the lexer
follows the texts and comments of Rust (`syntax/lexer/verbatim.rs`), and nothing else of it.

`carnelian run` goes the same way, with a small project in the folder for temporary files.
