//! What the command does with its arguments.

use std::io::{self, Write};

use crate::cargo::{cargo, Makes};
use crate::cli::explain::explain;
use crate::cli::files::{build, check, eject, format, start, stubs};
use crate::cli::new::{new, Kind};
use crate::serve::serve;

/// Every way to call the command.
const USAGE: &str = "\
usage: carnelian new NAME [--lib | --python]   start a new project
       carnelian check FILE...                 say what is wrong
       carnelian run FILE [ARGUMENTS...]       run its `def main():`
       carnelian run --release FILE ...        build it to be fast, then run it
       carnelian build FILE [-o OUT.rs]        write the Rust it becomes
       carnelian cargo ...                     run cargo, with errors at the lines of `.crn` files
       carnelian eject                         keep the Rust of a project, without Carnelian
       carnelian stubs FILE... [-o OUT.pyi]    write what Python can use of them
       carnelian format [--check] FILE...      lay out files, or say which ones are not
       carnelian explain FILE...               say what they copy, and why
       carnelian serve                         tell an editor what is wrong, while somebody writes
       carnelian --help | --version";

/// All went well.
pub const DONE: i32 = 0;
/// A program is wrong.
pub const WRONG: i32 = 1;
/// The command could not do what was asked.
pub const FAILED: i32 = 2;

/// Where the command writes.
pub struct Streams<'a> {
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
}

/// Runs the command on `args`, without the program name, and gives its exit code.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<i32> {
    let mut to = Streams { out, err };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    match args.as_slice() {
        [] | ["--help"] => writeln!(to.out, "{USAGE}")?,
        ["--version"] => writeln!(to.out, "carnelian {}", crate::VERSION)?,

        ["new", name] => return new(name, Kind::Program, &mut to),
        ["new", name, "--lib"] | ["new", "--lib", name] => {
            return new(name, Kind::Library, &mut to)
        }
        ["new", name, "--python"] | ["new", "--python", name] => {
            return new(name, Kind::Python, &mut to)
        }

        ["check", files @ ..] if !files.is_empty() => return check(files, &mut to),
        ["stubs", files @ .., "-o", made] if !files.is_empty() => {
            return stubs(files, Some(made), &mut to)
        }

        ["stubs", files @ ..] if !files.is_empty() => return stubs(files, None, &mut to),
        ["format", "--check", files @ ..] if !files.is_empty() => {
            return format(files, true, &mut to)
        }
        ["format", files @ ..] if !files.is_empty() => return format(files, false, &mut to),

        ["explain", files @ ..] if !files.is_empty() => return explain(files, &mut to),

        ["cargo", args @ ..] => return cargo(args, to.out, to.err),
        ["eject"] => return eject(&mut to),
        ["serve"] => {
            let is_over = serve(io::stdin(), &mut to.out)?;
            return Ok(if is_over { DONE } else { WRONG });
        }
        ["run", "--release", file, args @ ..] => return start(file, args, Makes::Release, &mut to),
        ["run", file, args @ ..] => return start(file, args, Makes::Program, &mut to),
        ["build", file] => return build(file, None, &mut to),
        ["build", file, "-o", made] => return build(file, Some(made), &mut to),

        _ => {
            writeln!(to.err, "carnelian: cannot do `{}`\n{USAGE}", args.join(" "))?;
            return Ok(FAILED);
        }
    }

    Ok(DONE)
}
