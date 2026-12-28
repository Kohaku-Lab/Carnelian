//! What the command does with its arguments.

use std::io::{self, Write};

const USAGE: &str = "usage: carnelian [--help | --version]";

/// Runs the command on `args`, without the program name, and gives its exit code.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<i32> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] | ["--help"] => writeln!(out, "{USAGE}")?,
        ["--version"] => writeln!(out, "carnelian {}", crate::VERSION)?,
        [first, ..] => {
            writeln!(err, "carnelian: cannot do `{first}`\n{USAGE}")?;
            return Ok(2);
        }
    }
    Ok(0)
}
