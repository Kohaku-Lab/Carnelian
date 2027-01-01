//! What the command does with its arguments.

use std::io::{self, Write};
use std::path::Path;

use crate::cargo::{self, cargo, Crates, Makes, NoStart, Shared};
use crate::cli::explain::explain;
use crate::cli::files::{build, check, compile_with_used, eject, format, read, stubs};
use crate::cli::new::{new, Kind};
use crate::cli::steps::steps;
use crate::cli::wasm::{save, wasm};
use crate::serve::serve;
use crate::types::Numbers;

/// Every way to call the command.
const USAGE: &str = "\
usage: carnelian new NAME [--lib | --python]   start a new project
       carnelian check FILE...                 say what is wrong
       carnelian run FILE [--] [ARGUMENTS...]  run its `def main():`
       carnelian run --release FILE ...        build it to be fast, then run it
       carnelian build FILE [-o OUT.rs]        write the Rust it becomes
       carnelian wasm FILE [-o OUT.wasm] [--release] [--target TARGET]
                                               build a WebAssembly module
       carnelian cargo ...                     run cargo, with errors at the lines of `.crn` files
       carnelian eject                         keep the Rust of a project, without Carnelian
       carnelian stubs FILE... [-o OUT.pyi]    write what Python can use of them
       carnelian format [--check] FILE...      lay out files, or say which ones are not
       carnelian explain FILE...               say what they copy, and why
       carnelian steps FILE [NAME]             show only function bodies, step by step
                                               for people, not programs: the format may change
       carnelian serve                         tell an editor what is wrong, while somebody writes
       carnelian --help | --version

Before FILE: --int i64|i32|bigint and --float f64|f32 override numeric defaults.";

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
    pub numbers: Numbers,
}

impl Streams<'_> {
    /// Opens the nearest project with just the overrides on this command.
    pub fn project(&mut self, file: &str) -> io::Result<Crates> {
        let crates = Crates::near(file).with_numbers(self.numbers);
        if let Ok(numbers) = crates.numbers() {
            if let Some(text) = numbers.description() {
                writeln!(self.err, "{file}: {text} ({})", crates.numeric_source())?;
            }
        }
        Ok(crates)
    }
}

/// Numeric options only before the first filename. Arguments to `main` are opaque.
fn options(args: &mut Vec<&str>, numbers: &mut Numbers) -> Result<(), String> {
    let Some(&command) = args.first() else { return Ok(()) };
    if !matches!(command, "run" | "wasm" | "check" | "build" | "steps" | "stubs" | "explain") {
        return Ok(());
    }

    let mut at = 1;
    while let Some(&flag) = args.get(at) {
        match flag {
            "--int" | "--float" => {
                let value = args.get(at + 1).ok_or_else(|| format!("{flag} needs a value"))?;
                numbers.set(&flag[2..], value)?;
                args.drain(at..at + 2);
            }

            "--release" => at += 1,
            "--target" | "-o" if command == "wasm" => at += 2,
            _ => break,
        }
    }
    Ok(())
}

/// What to do with the program built from a `main` function.
pub enum Action<'a> {
    Run(&'a [&'a str]),
    Wasm { target: &'a str, output: &'a Path },
}

/// Compiles the whole program, then runs it or writes its WebAssembly module.
pub fn start(path: &str, action: Action, makes: Makes, to: &mut Streams) -> io::Result<i32> {
    let Some(file) = read(path, to)? else {
        return Ok(FAILED);
    };

    let mut shared = Shared::default();
    let target = match action {
        Action::Run(_) => None,
        Action::Wasm { target, .. } => Some(target),
    };
    let mut crates = to.project(path)?.for_target(target);
    let Some((module, others, _)) = compile_with_used(&file, &mut crates, &mut shared, target, to)?
    else {
        return Ok(WRONG);
    };

    let rust = crate::rust(&module, &file);
    let name = &file.name;
    let why = match action {
        Action::Run(args) => {
            let args = args.strip_prefix(&["--"]).unwrap_or(args);
            match cargo::start(name, &module, &rust, &others, &crates, args, makes) {
                Ok(code) => return Ok(code),
                Err(why) => why,
            }
        }

        Action::Wasm { output, .. } => {
            let paths = others.iter().map(|(path, _)| path.as_path());
            let mut inputs = std::iter::once(Path::new(name)).chain(paths);
            if let Ok(dest) = output.canonicalize() {
                if inputs.any(|p| p.canonicalize().is_ok_and(|source| source == dest)) {
                    let message = "is a source file; choose another output with `-o`";
                    writeln!(to.err, "carnelian: {} {message}", output.display())?;
                    return Ok(FAILED);
                }
            }

            let built = cargo::executable(name, &module, &rust, &others, &crates, target, makes);
            match built {
                Ok(binary) => return save(&binary, output, to),
                Err(why) => why,
            }
        }
    };

    failed(name, why, &crates, to)
}

/// The reason a program could not be built or run.
fn failed(name: &str, why: NoStart, crates: &Crates, to: &mut Streams) -> io::Result<i32> {
    match why {
        NoStart::NoMain => writeln!(to.err, "carnelian: {name} has no `def main():` to run")?,
        NoStart::OnlyThere => writeln!(to.err, "carnelian: {name}: {}", crates.run_hint())?,
        NoStart::Failed(why) => return Err(why),
        NoStart::Broken { said, is_own: true } => {
            write!(to.err, "{said}")?;
            return Ok(WRONG);
        }

        NoStart::Broken { said, .. } => {
            let whose = "which can be a mistake of Carnelian";
            writeln!(to.err, "{said}carnelian: the Rust of {name} does not compile, {whose}")?;
        }
    }
    Ok(FAILED)
}

/// Runs the command on `args`, without the program name, and gives its exit code.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<i32> {
    match dispatch(args, &mut Streams { out, err, numbers: Numbers::default() }) {
        Ok(code) => Ok(code),
        Err(why) => {
            writeln!(err, "carnelian: {why}")?;
            Ok(FAILED)
        }
    }
}

/// The command named by the first argument.
fn dispatch(args: &[String], to: &mut Streams) -> io::Result<i32> {
    let mut args: Vec<&str> = args.iter().map(String::as_str).collect();
    if let Err(why) = options(&mut args, &mut to.numbers) {
        writeln!(to.err, "carnelian: {why}")?;
        return Ok(FAILED);
    }

    match args.as_slice() {
        [] | ["--help"] => writeln!(to.out, "{USAGE}")?,
        ["--version"] => writeln!(to.out, "carnelian {}", crate::VERSION)?,

        ["new", name] => return new(name, Kind::Program, to),
        ["new", name, "--lib"] | ["new", "--lib", name] => return new(name, Kind::Library, to),
        ["new", name, "--python"] | ["new", "--python", name] => {
            return new(name, Kind::Python, to)
        }

        ["check", files @ ..] if !files.is_empty() => return check(files, to),
        ["stubs", files @ .., "-o", made] if !files.is_empty() => {
            return stubs(files, Some(made), to)
        }

        ["stubs", files @ ..] if !files.is_empty() => return stubs(files, None, to),
        ["format", "--check", files @ ..] if !files.is_empty() => return format(files, true, to),
        ["format", files @ ..] if !files.is_empty() => return format(files, false, to),

        ["explain", files @ ..] if !files.is_empty() => return explain(files, to),

        ["cargo", args @ ..] => return cargo(args, to.out, to.err),
        ["eject"] => return eject(to),
        ["serve"] => {
            let is_over = serve(io::stdin(), &mut to.out)?;
            return Ok(if is_over { DONE } else { WRONG });
        }

        _ => return compile(&args, to),
    }

    Ok(DONE)
}

/// Runs one of the commands that compile a file, or says that there is no such command.
fn compile(args: &[&str], to: &mut Streams) -> io::Result<i32> {
    match args {
        ["run", "--release", file, args @ ..] => start(file, Action::Run(args), Makes::Release, to),
        ["run", file, args @ ..] => start(file, Action::Run(args), Makes::Program, to),
        ["wasm", args @ ..] => wasm(args, to),

        ["steps", file] => steps(file, None, to),
        ["steps", file, name] => steps(file, Some(name), to),
        ["build", file] => build(file, None, to),
        ["build", file, "-o", made] => build(file, Some(made), to),

        _ => {
            writeln!(to.err, "carnelian: cannot do `{}`\n{USAGE}", args.join(" "))?;
            Ok(FAILED)
        }
    }
}
