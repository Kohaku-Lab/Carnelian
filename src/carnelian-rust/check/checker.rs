//! What the check knows while it goes through a module.

use std::collections::{HashMap, HashSet};

use crate::check::nearest::nearest;
use crate::check::sharing::Owner;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::Param;
use crate::source::Span;
use crate::types::Type;

/// What a function takes and gives, or what a class holds.
#[derive(Clone)]
pub struct Head {
    pub params: Vec<Param>,
    /// The parameters as they were written.
    pub written: Vec<String>,
    /// For a class, the class itself.
    pub gives: Type,
    pub is_class: bool,
}

/// A name inside a function.
#[derive(Clone)]
pub struct Local {
    pub ty: Type,
    pub owner: Owner,
}

/// The names that are known, and what is wrong so far.
pub struct Checker {
    /// The functions and classes of the module.
    pub heads: HashMap<String, Head>,
    /// The names of the classes, which are known before their heads are.
    pub classes: HashSet<String>,
    /// The names inside the function that is being checked.
    pub locals: HashMap<String, Local>,
    /// What that function has to give.
    pub gives: Type,
    pub found: Vec<Diagnostic>,
}

impl Checker {
    /// A check that knows nothing yet.
    pub fn new() -> Self {
        Self {
            heads: HashMap::new(),
            classes: HashSet::new(),
            locals: HashMap::new(),
            gives: Type::None,
            found: Vec::new(),
        }
    }

    /// Runs `inside` with one more name, which is gone after it.
    pub fn with_local<T>(
        &mut self,
        name: &str,
        local: Local,
        inside: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let before = self.locals.insert(name.to_owned(), local);
        let result = inside(self);

        match before {
            Some(before) => self.locals.insert(name.to_owned(), before),
            None => self.locals.remove(name),
        };
        result
    }

    /// Notes a mistake without a repair.
    pub fn wrong(&mut self, kind: Kind, span: Span, message: impl Into<String>) {
        self.found.push(Diagnostic::new(kind, span, message));
    }

    /// Notes a type mistake with a repair.
    pub fn wrong_type(&mut self, span: Span, message: String, means: &str, write: String) {
        self.found.push(Diagnostic::new(Kind::Type, span, message).or(means, write));
    }

    /// Notes that a name is not there, and offers the nearest of `known`.
    pub fn unknown<'a>(
        &mut self,
        span: Span,
        message: String,
        name: &str,
        known: impl Iterator<Item = &'a str>,
    ) {
        let wrong = Diagnostic::new(Kind::Name, span, message);

        self.found.push(match nearest(name, known) {
            Some(near) => wrong.or("the nearest name", near),
            None => wrong,
        });
    }
}
