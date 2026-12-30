//! What the command does when it builds a Carnelian file as WebAssembly.

use std::path::Path;
use std::{fs, io};

use crate::cargo::{self, Crates, Makes, NoStart};
use crate::cli::files::{compile_with_used, read};
use crate::cli::run::{Streams, DONE, FAILED, WRONG};

/// The default Rust target for a standalone WebAssembly module.
pub const WASM_TARGET: &str = "wasm32-unknown-unknown";

/// Builds a file as a WebAssembly module and writes it to an output path, or beside the source file.
pub fn wasm(
    path: &str,
    target: &str,
    made: Option<&str>,
    makes: Makes,
    to: &mut Streams,
) -> io::Result<i32> {
    if !target.starts_with("wasm") {
        writeln!(to.err, "carnelian: target {target} is not a WebAssembly target")?;
        return Ok(FAILED);
    }

    let Some(file) = read(path, to)? else {
        return Ok(FAILED);
    };

    let mut crates = Crates::near(path);
    let Some((module, others)) = compile_with_used(&file, &mut crates, to)? else {
        return Ok(WRONG);
    };

    let rust = crate::rust(&module, &file);
    let wasm = match cargo::wasm(&file.name, &module, &rust, &others, &crates, target, makes) {
        Ok(wasm) => wasm,
        Err(why) => return failed(why, &file.name, &crates, to),
    };

    let output = made
        .map(Path::new)
        .map(Path::to_owned)
        .unwrap_or_else(|| Path::new(path).with_extension("wasm"));
    if let Err(why) = fs::copy(&wasm, &output) {
        writeln!(to.err, "carnelian: cannot write {}: {why}", output.display())?;
        return Ok(FAILED);
    }
    writeln!(to.out, "{}", output.display())?;
    Ok(DONE)
}

/// Says why the WebAssembly build did not complete.
fn failed(why: NoStart, name: &str, crates: &Crates, to: &mut Streams) -> io::Result<i32> {
    match why {
        NoStart::NoMain => writeln!(to.err, "carnelian: {name} has no main function to compile")?,
        NoStart::OnlyThere => writeln!(to.err, "carnelian: {}", crates.run_hint())?,
        NoStart::Failed(why) => writeln!(to.err, "carnelian: cannot build wasm: {why}")?,
        NoStart::Broken { said, is_own: true } => write!(to.err, "{said}")?,
        NoStart::Broken { said, .. } => {
            write!(to.err, "{said}")?;
            writeln!(to.err, "carnelian: the WebAssembly module does not compile")?;
        }
    }
    Ok(FAILED)
}
