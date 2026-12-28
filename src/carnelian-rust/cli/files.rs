//! What the command does with files.

use std::fs;
use std::io;

use crate::backend::rust::Rust;
use crate::cli::run::{Streams, DONE, FAILED, WRONG};
use crate::compile;
use crate::diagnostics::render;
use crate::source::SourceFile;

/// Says everything that is wrong with the files.
pub fn check(files: &[&str], to: &mut Streams) -> io::Result<i32> {
    let mut worst = DONE;

    for file in files {
        if let Err(code) = rust_of(file, to)? {
            worst = worst.max(code);
        }
    }

    Ok(worst)
}

/// Writes the Rust of a file to `made`, or to the terminal.
pub fn build(file: &str, made: Option<&str>, to: &mut Streams) -> io::Result<i32> {
    let rust = match rust_of(file, to)? {
        Ok(rust) => rust,
        Err(code) => return Ok(code),
    };

    let Some(made) = made else {
        write!(to.out, "{}", rust.text)?;
        return Ok(DONE);
    };

    match fs::write(made, rust.text) {
        Ok(()) => Ok(DONE),
        Err(why) => {
            writeln!(to.err, "carnelian: cannot write {made}: {why}")?;
            Ok(FAILED)
        }
    }
}

/// The Rust of a file, or the exit code after what is wrong was said.
fn rust_of(path: &str, to: &mut Streams) -> io::Result<Result<Rust, i32>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(why) => {
            writeln!(to.err, "carnelian: cannot read {path}: {why}")?;
            return Ok(Err(FAILED));
        }
    };

    let file = SourceFile::new(path.replace('\\', "/"), &text);
    match compile(&file) {
        Ok(rust) => Ok(Ok(rust)),
        Err(found) => {
            for one in &found {
                writeln!(to.err, "{}", render(one, &file))?;
            }
            Ok(Err(WRONG))
        }
    }
}
