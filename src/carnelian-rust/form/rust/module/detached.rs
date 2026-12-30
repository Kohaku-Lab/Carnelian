//! What runs without Python's GIL.

use std::collections::BTreeMap;

use crate::form::rust::Module;
use crate::program::Mode;
use crate::source::Span;
use crate::types::Type;

/// The functions that Python may call without the GIL, over a copy of those that meet containers.
///
/// The copy has pointers of one thread. All that goes in and comes out is plain data.
#[derive(Clone, Debug, Default)]
pub struct Detached {
    /// The copied functions, and nothing else.
    pub module: Module,
    pub entries: Vec<Entry>,
}

impl Detached {
    /// For each function by its name in the program, whether it tells which containers come again.
    pub fn names(&self) -> BTreeMap<String, bool> {
        self.entries.iter().map(|one| (one.written.clone(), one.tells)).collect()
    }
}

/// A function that takes data, and gives data back.
#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    /// Its name in the program.
    pub written: String,
    /// Whether it calls a copy, and not the function itself.
    pub is_copied: bool,
    pub params: Vec<EntryParam>,
    pub gives: Type,
    /// Whether the outer container of the result has no pointer.
    pub gives_own: bool,
    pub fails: Option<Failure>,
    /// Whether a container may come out that was met before, so that the result says which.
    pub tells: bool,
    pub span: Span,
}

/// What such a function takes.
#[derive(Clone, Debug)]
pub struct EntryParam {
    pub name: String,
    pub ty: Type,
    pub mode: Mode,
    pub is_view: bool,
    /// Whether the function in the program takes a reference.
    pub is_lent: bool,
}

/// The type of an error where Python gets it.
#[derive(Clone, Debug)]
pub struct Failure {
    pub ty: String,
    /// Each error with its variant. The name of that is empty where there is only one error.
    pub cases: Vec<(String, String)>,
}
