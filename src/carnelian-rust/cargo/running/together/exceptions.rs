//! Which files of a project know the exceptions of errors.
//!
//! An error comes to Python from a file that may know nothing of what caused it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::cargo::running::together::paths::{norm_path, relative};
use crate::program::{KnownErrors, Program};
use crate::stdlib::python_exception;

/// The files of a project, and those among them that know an exception.
#[derive(Default)]
pub struct Exceptions {
    files: BTreeSet<PathBuf>,
    knows: BTreeSet<PathBuf>,
}

impl Exceptions {
    /// Notes whether a file has an error that Python has, or gives one of the language or its library as a cause.
    pub fn note(&mut self, program: &Program, here: &Path) {
        let here = norm_path(here);
        let has_own = program.classes.iter().any(|one| one.is_error && one.is_python);

        // Every binding knows an `IoError`.
        let is_known = |name: &String| name != "IoError" && python_exception(name).is_some();
        let gives = program.causes.edges.values().flatten().any(is_known);
        if has_own || gives {
            self.knows.insert(here.clone());
        }
        self.files.insert(here);
    }

    /// Says to a file whom it can ask.
    pub fn share(&self, program: &mut Program, here: &Path) {
        if !program.needs.goes_to_python {
            return;
        }

        let here = norm_path(here);
        let others = self.knows.iter().filter(|one| **one != here);
        let others = others.map(|one| format!("super::{}::python", relative(&here, one)));
        program.known_errors = KnownErrors {
            others: others.collect(),
            is_asked: self.files.len() > 1 && self.knows.contains(&here),
        };
    }
}
