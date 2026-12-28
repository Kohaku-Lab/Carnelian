//! What the check knows while it goes through a module.

use std::collections::HashMap;

use crate::check::nearest::nearest;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::Param;
use crate::source::Span;
use crate::types::Type;

/// What a function takes and gives.
#[derive(Clone)]
pub struct Head {
    pub params: Vec<Param>,
    pub gives: Type,
}

/// The names that are known, and what is wrong so far.
pub struct Checker {
    /// The functions of the module.
    pub heads: HashMap<String, Head>,
    /// The names inside the function that is being checked.
    pub locals: HashMap<String, Type>,
    /// What that function has to give.
    pub gives: Type,
    pub found: Vec<Diagnostic>,
}

impl Checker {
    /// A check that knows nothing yet.
    pub fn new() -> Self {
        Self { heads: HashMap::new(), locals: HashMap::new(), gives: Type::None, found: Vec::new() }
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
