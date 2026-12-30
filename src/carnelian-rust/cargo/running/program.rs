//! Running a file that has a `main`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fs, io};

use crate::backend::rust::Rust;
use crate::cargo::crates::Crates;
use crate::cargo::running::project::{Makes, Project};
use crate::cargo::running::together::together;
use crate::lower::forms::Module;

/// Why a program did not start.
pub enum NoStart {
    /// It has no `main` that can be called.
    NoMain,
    /// Its Rust is wrong, and rustc said this. `is_own` says that the user wrote that Rust.
    Broken { said: String, is_own: bool },
    /// Only the project that it is in can build it.
    OnlyThere,
    /// Something else stood in the way.
    Failed(io::Error),
}

/// Builds the file at `path` as `makes` says, which uses `crates` and the files in `others`, and runs
/// its `main`. Gives the exit code.
pub fn start(
    path: &str,
    module: &Module,
    rust: &Rust,
    others: &[(PathBuf, Rust)],
    crates: &Crates,
    args: &[&str],
    makes: Makes,
) -> Result<i32, NoStart> {
    let main = main_of(module).ok_or(NoStart::NoMain)?;
    if crates.used_project() {
        return Err(NoStart::OnlyThere);
    }

    let all = together((Path::new(path), rust), others).map_err(NoStart::Failed)?;
    let main = main.replace("program::main()", &format!("{}::main()", all.ways[Path::new(path)]));

    let whole = fs::canonicalize(path).map_err(NoStart::Failed)?;
    let project = Project::of(&[whole], makes);
    project.write(&all, &main, &crates.needs()).map_err(NoStart::Failed)?;
    let program = project.build("").map_err(NoStart::Failed)?;
    let program = program.map_err(|(said, is_own)| NoStart::Broken { said, is_own })?;

    let status = Command::new(program).args(args).status().map_err(NoStart::Failed)?;
    Ok(status.code().unwrap_or(1))
}

/// Builds the file at `path` for a WebAssembly target. Gives the generated module, or why it could not be built.
pub fn wasm(
    path: &str,
    module: &Module,
    rust: &Rust,
    others: &[(PathBuf, Rust)],
    crates: &Crates,
    target: &str,
    makes: Makes,
) -> Result<PathBuf, NoStart> {
    let main = main_of(module).ok_or(NoStart::NoMain)?;
    if crates.used_project() {
        return Err(NoStart::OnlyThere);
    }

    let all = together((Path::new(path), rust), others).map_err(NoStart::Failed)?;
    let main = main.replace("program::main()", &format!("{}::main()", all.ways[Path::new(path)]));

    let whole = fs::canonicalize(path).map_err(NoStart::Failed)?;
    let project = Project::of(&[whole], makes);
    project.write(&all, &main, &crates.needs()).map_err(NoStart::Failed)?;
    let program = project.build_for("", Some(target)).map_err(NoStart::Failed)?;
    program.map_err(|(said, is_own)| NoStart::Broken { said, is_own })
}

/// The `main.rs` that calls the `main` of a module, if it has one that takes nothing.
fn main_of(module: &Module) -> Option<String> {
    let main = module.functions.iter().find(|one| one.name == "main" && one.public)?;
    if !main.params.is_empty() {
        return None;
    }

    let call = match main.raises {
        true => RAISING.split_once("\n\n").map_or("", |(_, call)| call).trim(),
        false => "program::main();",
    };
    let text = MAIN.replace("{TRACEBACK}", crate::backend::rust::TRACEBACK);
    Some(text.replace("{CALL}", call))
}

/// The program around a module, with `{CALL}` where the call of its `main` belongs.
const MAIN: &str = include_str!("sources/main.rs");
/// The call of a `main` that may raise an error.
const RAISING: &str = include_str!("sources/raising.rs");
