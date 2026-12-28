//! The `carnelian` binary.

use std::{env, io, process};

/// Runs the command and ends with its exit code.
fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let code = carnelian::cli::run(&args, &mut io::stdout(), &mut io::stderr())?;
    process::exit(code)
}
