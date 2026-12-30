//! What a whole project needs as soon as one of its files does.

use crate::program::Program;

/// What every file of a project has to bring along, because one of them uses it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    /// It asks at runtime which class an object has.
    pub tests_types: bool,
    pub copies_deeply: bool,
    /// An object may be in itself.
    pub goes_round: bool,
}

impl Needs {
    /// Adds what a file needs, and the standard modules with it.
    pub fn note(&mut self, program: &Program) {
        self.tests_types |= program.needs.tests_types;
        self.copies_deeply |= program.needs.copies_deeply;
        self.goes_round |= program.needs.goes_round;
        program.library.values().for_each(|one| self.note(&one.0));
    }
}
