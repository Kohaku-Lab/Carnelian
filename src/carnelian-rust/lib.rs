//! Carnelian: a statically typed language that reads like Python and compiles to Rust.
//!
//! The modules, from the bottom to the top. Each may use only those before it
//! (`tests/compiler/layers.rs`):
//! - source: files and positions in them
//! - diagnostics: what is wrong, where, and how to repair it
//! - syntax: text to tree, and tree to text
//! - types: types, signatures and the built-in functions
//! - imports: the public API of Rust crates, as signatures
//! - program: a program whose names and types are settled
//! - check: tree to program, with every rule of the language
//! - lower: program to the few forms the backends know
//! - backend: Rust source, and its Python binding
//! - cargo: runs cargo and maturin, and brings their errors back to the `.crn` file
//! - cli: the `carnelian` command

pub mod backend;
pub mod cargo;
pub mod check;
pub mod cli;
pub mod diagnostics;
pub mod imports;
pub mod lower;
pub mod program;
pub mod source;
pub mod syntax;
pub mod types;

use backend::rust::Rust;
pub use cargo::{build, eject, Crates};
use diagnostics::Diagnostic;
use lower::forms::Module;
use program::Program;
use source::SourceFile;

/// The Rust of a `.crn` file, or everything that is wrong with it.
pub fn compile(file: &SourceFile) -> Result<Rust, Vec<Diagnostic>> {
    compile_with(file, &mut Crates::near(&file.name))
}

/// The same with the crates that its project uses.
pub fn compile_with(file: &SourceFile, crates: &mut Crates) -> Result<Rust, Vec<Diagnostic>> {
    forms(file, crates).map(|module| rust(&module, file))
}

/// The Rust of what a file became.
pub fn rust(module: &Module, file: &SourceFile) -> Rust {
    let mut out = backend::rust::print(module, file);

    if let Some(one) = &module.python {
        backend::python::binding(&mut out, one);
    }
    out
}

/// The `.pyi` stub for what several `.crn` files show to Python, or what is wrong with each.
pub fn stubs(files: &[SourceFile]) -> Result<String, Vec<Vec<Diagnostic>>> {
    let (mut found, mut all) = (Vec::new(), Vec::new());
    for file in files {
        match forms(file, &mut Crates::near(&file.name)) {
            Ok(module) => {
                all.extend(module.python);
                found.push(Vec::new());
            }
            Err(wrong) => found.push(wrong),
        }
    }

    match found.iter().all(Vec::is_empty) {
        true => Ok(backend::python::stubs(&all)),
        false => Err(found),
    }
}

/// What the backends write of a file, or everything that is wrong with it.
pub fn forms(file: &SourceFile, crates: &mut Crates) -> Result<Module, Vec<Diagnostic>> {
    program(file, crates).map(|program| lower::lower(&program, file, false))
}

/// The Rust that takes the place of a file for good, with its comments, or everything that is wrong with
/// the file.
pub fn replacement(file: &SourceFile, crates: &mut Crates) -> Result<Rust, Vec<Diagnostic>> {
    let program = program(file, crates)?;
    let rust = rust(&lower::lower(&program, file, true), file);
    Ok(backend::rust::with_comments(rust, file))
}

/// The program of a file, or everything that is wrong with it.
fn program(file: &SourceFile, crates: &mut Crates) -> Result<Program, Vec<Diagnostic>> {
    let (module, found) = syntax::parse(file);
    if !found.is_empty() {
        return Err(found);
    }

    let names = module.imports.iter().filter_map(|import| import.path.first());
    names.for_each(|name| crates.look_into(&name.text));
    let (program, found) = check::check(&module, crates.apis());
    match found.is_empty() {
        true => Ok(program),
        false => Err(found),
    }
}

/// Version of the crate and of the wheel.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
