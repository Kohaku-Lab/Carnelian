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
//! - layout: how a type and its home are represented in Rust
//! - form: the few forms of Rust that a program becomes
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
pub mod layout;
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
use homes::{Below, Lends, Summaries};
use program::{Library, Program};
use source::SourceFile;
use syntax::tree::Import;
use types::Numbers;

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
    stubs_with(files, types::Numbers::default())
}

/// A stub with the same command-line numeric choices as a build.
fn stubs_with(files: &[SourceFile], numbers: Numbers) -> Result<String, Vec<Vec<Diagnostic>>> {
    let (mut found, mut all) = (Vec::new(), Vec::new());
    let mut header = String::new();

    for file in files {
        let mut crates = Crates::near(&file.name).with_numbers(numbers);

        match forms(file, &mut crates) {
            Ok(module) => {
                if let Some(description) = crates.description() {
                    header += &format!("# {description}\n");
                }
                all.extend(module.python);
                found.push(Vec::new());
            }
            Err(wrong) => found.push(wrong),
        }
    }

    match found.iter().all(Vec::is_empty) {
        true => Ok(header + &backend::python::stubs(&all)),
        false => Err(found),
    }
}

/// What the backends write of a file, or everything that is wrong with it.
pub fn forms(file: &SourceFile, crates: &mut Crates) -> Result<Module, Vec<Diagnostic>> {
    cargo::Shared::default().forms(file, crates, false)
}

/// The Rust replacement for a file with its comments, or its diagnostics.
pub fn replacement(file: &SourceFile, crates: &mut Crates) -> Result<Rust, Vec<Diagnostic>> {
    cargo::Shared::default().compile(file, crates, true)
}

/// What each function of a file does, step by step, or everything that is wrong with the file.
pub fn steps_text(file: &SourceFile, crates: &mut Crates) -> Result<String, Vec<Diagnostic>> {
    let program = program(file, crates)?;
    let all = program.all_functions().map(|(one, class)| {
        let class = class.map(|class| format!("{class}.")).unwrap_or_default();

        let said = steps::describe(one, file);
        format!("{class}{}\n{said}", one.name)
    });
    Ok(all.collect::<Vec<_>>().join("\n"))
}

/// The parameters that stay with the caller for each function of a file, or its diagnostics.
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

/// The program with the effects of local and imported functions, or its diagnostics.
fn known(file: &SourceFile, crates: &mut Crates) -> Result<(Program, Summaries), Vec<Diagnostic>> {
    checked(file, crates).map(|read| (read.program, read.summaries))
}

/// The program of a file, or everything that is wrong with it.
fn program(file: &SourceFile, crates: &mut Crates) -> Result<Program, Vec<Diagnostic>> {
    checked(file, crates).map(|read| read.program)
}

/// A file as the checks see it.
#[derive(Default)]
struct Read {
    program: Program,
    /// Everything that is wrong with it.
    found: Vec<Diagnostic>,
    /// What it offers to others.
    exports: Exports,
    /// What its functions do with what they get.
    summaries: Summaries,
}

/// A file with nothing wrong in it, or everything that is.
fn checked(file: &SourceFile, crates: &mut Crates) -> Result<Read, Vec<Diagnostic>> {
    let (mut module, found) = syntax::parse(file);
    if !found.is_empty() {
        return Err(crates.with_manifest_error(found));
    }
    if let Some(key) = crates.files.standard() {
        for import in &mut module.imports {
            stdlib::absolute(key, import).map_err(|wrong| vec![wrong])?;
        }
    }

    let read = analyze(file, &module, crates);
    match read.found.is_empty() {
        true => Ok(read),
        false => Err(read.found),
    }
}

/// The checked parts of a file, including what an editor can use while there are mistakes.
fn analyze(file: &SourceFile, module: &syntax::tree::Module, crates: &mut Crates) -> Read {
    if let Some(wrong) = crates.module_conflict(&file.name) {
        return Read { found: crates.with_manifest_error(vec![wrong]), ..Read::default() };
    }
    match crates.numbers() {
        Ok(numbers) => analyze_imports(file, module, crates, numbers),
        Err(wrong) => crates.recover(file, module, wrong),
    }
}

/// Collects the declarations and effects from each of the imports.
fn analyze_imports(
    file: &SourceFile,
    module: &syntax::tree::Module,
    crates: &mut Crates,
    numbers: Numbers,
) -> Read {
    let (mut library, mut raised) = (Library::new(), BTreeMap::new());
    let (mut near, mut lends, mut views) = (Near::new(), Lends::new(), program::Views::new());
    let (mut causes, mut summaries) = (program::Causes::default(), Summaries::new());
    let sqlite = (crates.files.standard() == Some("sqlite")).then(imports::Api::sqlite);

    for import in &module.imports {
        let Some(path) = near_path(import) else {
            if let Some(name) = import.path.first().filter(|_| sqlite.is_none()) {
                crates.look_into(&name.text);
            }
            continue;
        };

        if import.is_own() {
            near.insert(path, crates.own_types());
            continue;
        }

        let offered = offered(file, import, crates).map(|offered| {
            raised.extend(form::declarations::imported_errors(&path, offered.raised));
            causes.include(&offered.causes, |name| moved(&path, name));

            let far = offered.lends.into_iter();
            lends.extend(far.map(|(one, all)| (moved(&path, &one), all)));

            views.extend(offered.views.into_iter().map(|(one, all)| (moved(&path, &one), all)));
            let far = offered.summaries.iter();
            summaries.extend(far.map(|(name, one)| (moved(&path, name), one.seen_by(&path))));
            library.extend(offered.library);
            offered.exports.seen_by(&path)
        });
        near.insert(path, offered);
    }

    let apis = sqlite.as_ref().unwrap_or_else(|| crates.apis());
    let (mut program, found, exports) =
        check::check_target(module, file, apis, &near, crates.pointer_bytes(), numbers);
    program.causes.include(&causes, str::to_owned);
    (program.raised, program.library) = (raised, library);
    (program.lends, program.views) = (lends, views);

    let mut read = Read { program, found, exports, summaries };
    read.homes(file);
    read.found.retain(|d| Some(&d.message) != crates.blocked.as_ref());
    read
}

impl Read {
    /// Checks ownership and records the effects of the functions in this file.
    fn homes(&mut self, file: &SourceFile) {
        let wrong: Vec<_> = self.found.iter().map(|one| one.span).collect();
        let more;
        (more, self.program.lends, self.summaries) =
            homes::check(&mut self.program, file, &wrong, &self.summaries, &Below::default());
        self.found.extend(more);
        self.found.sort_by_key(|one| one.span.start);
    }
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
        Ok(Read { mut program, exports, summaries, .. }) => {
            let mut library = std::mem::take(&mut program.library);
            let lends = program.lends.clone();
            let views = program.views.clone();
            let causes = program.causes.offered(&other);
            let raised = form::declarations::Errors::new(&program).entries;

            if let Some(key) = crates.files.standard() {
                library.insert(key.to_owned(), Arc::new((program, other.clone())));
            }
            Ok(Offered { exports, raised, causes, lends, views, summaries, library })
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
