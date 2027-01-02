//! Which files of a project know the exceptions of errors, and who may ask them.
//!
//! An error comes to Python from a file that may know nothing of what caused it. A file asks only those that are always
//! compiled with it, and without being told of any it asks nobody.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::cargo::running::together::paths::{norm_path, relative};
use crate::program::{Class, KnownErrors, Program};
use crate::stdlib::python_exception;
use crate::types::builtins::family;

/// For each file the ones that are always compiled with it.
pub type Together = BTreeMap<PathBuf, BTreeSet<PathBuf>>;

/// The files that know an exception, and whom each may ask.
#[derive(Default)]
pub struct Exceptions {
    knows: BTreeSet<PathBuf>,
    together: Together,
}

impl Exceptions {
    /// Notes whether a file has an error that Python has, or gives one of the language or its library as a cause,
    /// as one before another, or in the place of any error.
    pub fn note(&mut self, program: &Program, here: &Path) {
        let has_own = program.classes.iter().any(|one| one.is_error && one.is_python);

        // Every binding knows an `IoError`.
        let is_known = |name: &String| name != "IoError" && python_exception(name).is_some();
        let gives = program.causes.edges.values().flatten().chain(&program.causes.before_io);
        let gives = gives.into_iter().any(is_known);
        if has_own || gives || opens(program) {
            self.knows.insert(norm_path(here));
        }
    }

    /// Lets files ask each other.
    pub fn compile(&mut self, together: Together) {
        self.together = together;
    }

    /// Says to a file whom it can ask, and whether others ask it.
    pub fn share(&self, program: &mut Program, here: &Path) {
        if !program.needs.goes_to_python {
            return;
        }

        let here = norm_path(here);
        let near = self.together.get(&here).into_iter().flatten();
        let others = near.filter(|one| **one != here && self.knows.contains(*one));
        let others = others.map(|one| format!("super::{}::python", relative(&here, one)));

        let asks =
            |(from, near): (&PathBuf, &BTreeSet<PathBuf>)| *from != here && near.contains(&here);
        program.known_errors = KnownErrors {
            others: others.collect(),
            is_asked: self.knows.contains(&here) && self.together.iter().any(asks),
        };
    }
}

/// Whether errors of the library may leave a file as any error.
fn opens(program: &Program) -> bool {
    let methods = program.classes.iter().flat_map(|class| &class.methods);
    let mut raises = program.functions.iter().chain(methods).flat_map(|one| &one.raises);
    let has_library = |class: &Class| class.is_error && python_exception(&class.name).is_some();
    raises.any(|error| family(error).is_some()) && program.others.iter().any(has_library)
}

/// Files that are all written to one file of Rust.
pub fn in_one<'a>(files: impl IntoIterator<Item = &'a Path>) -> Together {
    let all: BTreeSet<PathBuf> = files.into_iter().map(norm_path).collect();
    all.iter().map(|one| (one.clone(), all.clone())).collect()
}

/// Files of which each folder is a file of Rust. The one for the folder `text` is part of `text.crn`, where that is
/// there. Otherwise only the project knows who includes it, and a folder never knows who includes its own.
pub fn in_folders<'a>(files: impl IntoIterator<Item = &'a Path>) -> Together {
    let mut folders: BTreeMap<PathBuf, BTreeSet<PathBuf>> = BTreeMap::new();
    for file in files.into_iter().map(norm_path) {
        let folder = file.parent().unwrap_or(Path::new("")).to_owned();
        folders.entry(folder).or_default().insert(file);
    }

    let mut together = Together::new();
    for (folder, files) in &folders {
        let near = below(folder, &folders);
        together.extend(files.iter().map(|file| (file.clone(), near.clone())));
    }
    together
}

/// The files of a folder, and those of each folder that they bring along.
fn below(folder: &Path, folders: &BTreeMap<PathBuf, BTreeSet<PathBuf>>) -> BTreeSet<PathBuf> {
    let files = folders.get(folder).into_iter().flatten();
    let inner = files.clone().flat_map(|file| below(&file.with_extension(""), folders));
    files.cloned().chain(inner).collect()
}
