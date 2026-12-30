//! Carnelian: a statically typed language that reads like Python and compiles to Rust.
//!
//! The modules, from the bottom to the top. Each may use only those before it
//! (`tests/compiler/layers.rs`):
//! - source: files and positions in them
//! - diagnostics: what is wrong, where, and how to repair it
//! - syntax: text to tree, and tree to text
//! - stdlib: the embedded Carnelian modules
//! - types: types, signatures and the built-in functions
//! - imports: the public API of Rust crates, as signatures
//! - contracts: what every operation does with what it gets, and how Rust writes it
//! - program: a program whose names and types are settled
//! - check: tree to program, with every rule of the language
//! - steps: program to what it does, one thing after the other
//! - homes: whether what a program says about its objects holds, by its steps
//! - form: the few forms of Rust that a program becomes
//! - lower: program to the few forms the backends know
//! - backend: Rust source, and its Python binding
//! - cargo: runs cargo and maturin, and brings their errors back to the `.crn` file
//! - serve: a language server for editors
//! - cli: the `carnelian` command

pub mod backend;
pub mod cargo;
pub mod check;
pub mod cli;
pub mod contracts;
pub mod diagnostics;
pub mod form;
pub mod homes;
pub mod imports;
pub mod lower;
pub mod program;
pub mod serve;
pub mod source;
mod stdlib;
pub mod steps;
pub mod syntax;
pub mod types;

use std::collections::BTreeMap;
use std::sync::Arc;

use backend::rust::Rust;
pub use cargo::{build, eject, Crates};
use cargo::{Found, Offered};
use check::{moved, near_path, Exports, Near};
use diagnostics::Diagnostic;
use form::rust::Module;
use homes::Lends;
use program::{Library, Program};
use source::SourceFile;
use syntax::tree::Import;

/// The Rust of a `.crn` file, or everything that is wrong with it.
pub fn compile(file: &SourceFile) -> Result<Rust, Vec<Diagnostic>> {
    compile_with(file, &mut Crates::near(&file.name))
}

/// The same with the crates that its project uses.
pub fn compile_with(file: &SourceFile, crates: &mut Crates) -> Result<Rust, Vec<Diagnostic>> {
    cargo::Shared::default().compile(file, crates, false)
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
    cargo::Shared::default().forms(file, crates, false)
}

/// The Rust that takes the place of a file for good, with its comments, or everything that is wrong with
/// the file.
pub fn replacement(file: &SourceFile, crates: &mut Crates) -> Result<Rust, Vec<Diagnostic>> {
    cargo::Shared::default().compile(file, crates, true)
}

/// What each function of a file does, step by step, or everything that is wrong with the file.
pub fn steps_text(file: &SourceFile, crates: &mut Crates) -> Result<String, Vec<Diagnostic>> {
    let program = program(file, crates)?;
    let all = program.all_functions().map(|(one, class)| {
        let class = class.map(|class| format!("{class}.")).unwrap_or_default();

        let said = match steps::steps(one) {
            Ok(body) => steps::text(&body),
            Err(missing) => missing
                .iter()
                .map(|one| {
                    format!("missing {}: {}\n", one.what, &file.text[one.span.start..one.span.end])
                })
                .collect(),
        };
        format!("{class}{}\n{said}", one.name)
    });
    Ok(all.collect::<Vec<_>>().join("\n"))
}

/// How each function of a file has its things, beside its steps, or everything that is wrong with the file.
pub fn homes_text(file: &SourceFile, crates: &mut Crates) -> Result<String, Vec<Diagnostic>> {
    let all = homes::all(&program(file, crates)?);
    let all = all.iter().map(|(name, body, homes)| format!("{name}\n{}", homes::text(body, homes)));
    Ok(all.collect::<Vec<_>>().join("\n"))
}

/// The names of the parameters that stay with the caller, for each function of a file, or everything that is
/// wrong with the file.
pub fn lent(
    file: &SourceFile,
    crates: &mut Crates,
) -> Result<BTreeMap<String, Vec<String>>, Vec<Diagnostic>> {
    let program = program(file, crates)?;
    let all = program.all_functions().map(|(one, class)| {
        let class = class.map(|class| format!("{class}.")).unwrap_or_default();
        let name = format!("{class}{}", one.name);

        let places = program.lends.get(&name).into_iter().flatten();
        let names = places.map(|at| one.vars[*at].name.clone()).collect();
        (name, names)
    });
    Ok(all.collect())
}

/// The program of a file, or everything that is wrong with it.
fn program(file: &SourceFile, crates: &mut Crates) -> Result<Program, Vec<Diagnostic>> {
    checked(file, crates).map(|(program, _)| program)
}

/// The program of a file with what it offers to others, or everything that is wrong with it.
fn checked(file: &SourceFile, crates: &mut Crates) -> Result<(Program, Exports), Vec<Diagnostic>> {
    let (mut module, found) = syntax::parse(file);
    if !found.is_empty() {
        return Err(found);
    }

    if let Some(key) = crates.files.standard() {
        for import in &mut module.imports {
            stdlib::absolute(key, import).map_err(|wrong| vec![wrong])?;
        }
    }

    let (mut program, mut found, exports) = analyze(file, &module, crates);
    if program::by_steps() {
        let wrong: Vec<_> = found.iter().map(|one| one.span).collect();
        let (more, lends) = homes::check(&program, &wrong);
        program.lends = lends;
        found.extend(more);
        found.sort_by_key(|one| one.span.start);
    }
    match found.is_empty() {
        true => Ok((program, exports)),
        false => Err(found),
    }
}

/// The checked parts of a file, including what an editor can use while there are mistakes.
fn analyze(
    file: &SourceFile,
    module: &syntax::tree::Module,
    crates: &mut Crates,
) -> (Program, Vec<Diagnostic>, Exports) {
    if let Some(wrong) = crates.module_conflict(&file.name) {
        return (Program::default(), vec![wrong], Exports::default());
    }

    let mut library = Library::new();
    let (mut near, mut sets, mut lends) = (Near::new(), BTreeMap::new(), Lends::new());
    for import in &module.imports {
        let Some(path) = near_path(import) else {
            import.path.first().into_iter().for_each(|name| crates.look_into(&name.text));
            continue;
        };

        if import.is_own() {
            near.insert(path, crates.own_types());
            continue;
        }

        let offered = offered(file, import, crates).map(|offered| {
            let own = offered.sets.iter().map(|(one, set)| (moved(&path, one), moved(&path, set)));
            sets.extend(own);
            let far = offered.lends.into_iter();
            lends.extend(far.map(|(one, all)| (moved(&path, &one), all)));
            library.extend(offered.library);
            offered.exports.seen_by(&path)
        });
        near.insert(path, offered);
    }

    let (mut program, found, exports) = check::check(module, file, crates.apis(), &near);
    program.sets = sets;
    program.lends = lends;
    program.library = library;
    (program, found, exports)
}

/// What the file offers that an import in `file` is about, or why it cannot be used.
fn offered(file: &SourceFile, import: &Import, crates: &mut Crates) -> Result<Offered, String> {
    let (path, other) = match crates.files.find(file, import) {
        Found::Known(offered) => return Ok(*offered),
        Found::Missing(why) => return Err(why),
        Found::New(path, other) => (path, other),
    };

    crates.files.begin(path);
    let offered = match checked(&other, crates) {
        Ok((mut program, exports)) => {
            let mut library = std::mem::take(&mut program.library);
            let mut sets: BTreeMap<_, _> = lower::set_names(&program).into_iter().collect();
            sets.extend(program.sets.clone());
            let lends = program.lends.clone();
            if let Some(key) = crates.files.standard() {
                library.insert(key.to_owned(), Arc::new((program, other.clone())));
            }
            Ok(Offered { exports, sets, lends, library })
        }

        Err(found) if crates.files.standard().is_some() => {
            let said: Vec<_> = found.iter().map(|one| diagnostics::render(one, &other)).collect();
            Err(said.join("\n"))
        }
        Err(found) => {
            let count = if found.len() == 1 { "is a mistake" } else { "are mistakes" };
            Err(format!("there {count} in {0}, which `carnelian check {0}` shows", other.name))
        }
    };
    crates.files.end(&other, offered)
}

/// Version of the crate and of the wheel.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
