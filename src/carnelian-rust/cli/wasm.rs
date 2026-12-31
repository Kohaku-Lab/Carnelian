//! Builds a WebAssembly module beside a Carnelian file or at a chosen path.

use std::path::Path;
use std::{fs, io};

use crate::cargo::Makes;
use crate::cli::run::{start, Action, Streams, DONE, FAILED};
use crate::form::rust::{Helper, Module};
use crate::program::{ExprKind, Program, Stmt};
use crate::types::builtins::Function::{ReadBytes, ReadText, WriteBytes, WriteText};

/// Reads the file name, target and build options in any order.
pub fn wasm(mut args: &[&str], to: &mut Streams) -> io::Result<i32> {
    let (mut file, mut made, mut target) = (None, None, None);
    let mut makes = Makes::Program;
    while let Some((&word, rest)) = args.split_first() {
        args = rest;
        match (word, rest) {
            ("--release", _) if makes == Makes::Program => makes = Makes::Release,
            ("--target", [value, more @ ..]) if target.is_none() && !value.starts_with('-') => {
                target = Some(*value);
                args = more;
            }

            ("-o", [value, more @ ..]) if made.is_none() && !value.starts_with('-') => {
                made = Some(Path::new(value));
                args = more;
            }
            _ if !word.starts_with('-') && file.is_none() => file = Some(word),
            _ => return usage(to),
        }
    }

    let Some(path) = file else { return usage(to) };
    let target = target.unwrap_or("wasm32-unknown-unknown");
    if !matches!(target, "wasm32-unknown-unknown" | "wasm32-wasip1" | "wasm32-wasip2") {
        writeln!(to.err, "carnelian: target {target} is not a WebAssembly target supported here")?;
        return Ok(FAILED);
    }

    let default = Path::new(path).with_extension("wasm");
    let action = Action::Wasm { target, output: made.unwrap_or(&default) };
    start(path, action, makes, to)
}

/// Host facilities the selected target does not provide.
pub fn unsupported(module: &Module, program: &Program, target: &str) -> Option<String> {
    let uses = |helper| module.helpers.contains(&helper);
    if uses(Helper::Gate) || uses(Helper::Workers) {
        return Some(format!("synchronous `together` needs threads; {target} has none"));
    }
    if uses(Helper::BlockOn) {
        return Some(format!("the async runtime needs networking unavailable on {target}"));
    }

    let files = || {
        uses(Helper::Open)
            || uses(Helper::OpenTo)
            || program.all_functions().any(|(one, _)| reads_or_writes(&one.body))
    };
    if target == "wasm32-unknown-unknown" && files() {
        return Some(format!("{target} has no file system; use `--target wasm32-wasip1`"));
    }
    None
}

/// File operations that work on a path rather than an open file.
fn reads_or_writes(lines: &[Stmt]) -> bool {
    lines.iter().any(|line| {
        let mut files = false;
        for value in line.values() {
            value.walk(&mut |one| {
                if let ExprKind::Builtin { function, .. } = one.kind {
                    files |= matches!(function, ReadText | ReadBytes | WriteText | WriteBytes);
                }
            });
        }

        files || line.blocks().into_iter().any(reads_or_writes)
    })
}

/// Shows the options of this command.
fn usage(to: &mut Streams) -> io::Result<i32> {
    writeln!(to.err, "usage: carnelian wasm FILE [-o OUT.wasm] [--release] [--target TARGET]")?;
    Ok(FAILED)
}

/// Writes the module from Cargo's cache and prints its destination.
pub fn save(binary: &Path, output: &Path, to: &mut Streams) -> io::Result<i32> {
    if let Err(why) = replace(binary, output) {
        writeln!(to.err, "carnelian: cannot write {}: {why}", output.display())?;
        return Ok(FAILED);
    }
    writeln!(to.out, "{}", output.display())?;
    Ok(DONE)
}

/// Replaces an existing module only after the new one has been written in full.
fn replace(binary: &Path, output: &Path) -> io::Result<()> {
    let mut source = fs::File::open(binary)?;
    let next = output.with_extension(format!("wasm.{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&next)?;
    let copied = io::copy(&mut source, &mut file);
    drop(file);

    let result = copied.and_then(|_| fs::rename(&next, output));
    if result.is_err() {
        let _ = fs::remove_file(next);
    }
    result
}
