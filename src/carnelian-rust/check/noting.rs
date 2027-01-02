//! How the check notes what is wrong with a program.

use crate::check::checker::Checker;
use crate::check::nearest::nearest;
use crate::diagnostics::{Diagnostic, Edit, Kind};
use crate::source::Span;

/// A captured value that cannot outlive this function, with a way to save just the part it needs.
pub(crate) fn capture_error(name: &str, at: Span, write: String) -> Diagnostic {
    let message =
        format!("a stored function needs a value that stays the same, but looks at `{name}`");
    Diagnostic::new(Kind::Type, at, message)
        .or("give a function the value, and return this one", write)
}

impl Checker {
    /// Notes a mistake without a repair.
    pub fn wrong(&mut self, kind: Kind, span: Span, message: impl Into<String>) {
        self.found.push(Diagnostic::new(kind, span, message));
    }

    /// Whether something is noted already that is wrong in this part.
    pub fn is_said(&self, span: Span) -> bool {
        self.found.iter().any(|one| span.start <= one.span.start && one.span.end <= span.end)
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
            Some(near) => {
                let is_there = self.own_source.text.get(span.start..span.end) == Some(name);
                let change = is_there.then(|| vec![(span, near.to_owned())]);
                let edit = change.map(|changes| Edit { changes, keeps: false });
                wrong.or("the nearest name", near).edit(edit)
            }
            None => wrong,
        });
    }
}
