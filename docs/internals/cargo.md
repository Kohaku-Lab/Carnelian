# With cargo

## One file for a folder

`carnelian::build` writes one file for each folder, with a `pub mod` for each `.crn` file in it. Rust cannot
declare a module whose file is in `OUT_DIR`, so the user takes the file in with `include!`. One line for a folder
is less than one for each module, and a new `.crn` file needs no line at all.

The build script asks cargo to run again when anything in the folder changes. What it writes is only
written when it is different, because cargo builds again whatever is newer.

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
