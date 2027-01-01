//! What an `except` knows of the error that came, and what it can do with it.

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Handler, Role, StmtKind, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::{said, Type};

/// The name that stands for every error.
pub const EVERY: &str = "Exception";

/// The error that the lines at hand are for.
pub struct Caught {
    /// What the program calls it.
    pub name: Option<String>,
    /// Which error it is, if it can only be one.
    pub error: Option<String>,
    /// How many `try` there were around these lines.
    pub tries: usize,
}

impl Checker {
    /// The errors that these are for, and whether one is for all of them.
    pub(super) fn catches(&mut self, handlers: &[tree::Handler]) -> (Vec<String>, bool) {
        let mut catches: Vec<String> = Vec::new();
        let mut is_all = false;

        let names =
            handlers.iter().flat_map(|one| one.errors.iter().map(|name| (name, &one.errors)));
        for (name, together) in names {
            let full = self.handler_name(&name.text);
            let first = catches.iter().find(|one| self.may_meet(one, &full) && **one != full);
            let first = first.cloned();

            if is_all || catches.contains(&full) {
                let message = format!("an `except` above is for `{}` already", name.text);
                self.wrong(Kind::Error, name.span, message);
            } else if name.text == EVERY {
                is_all = true;
            } else if self.generic_error(&name.text) || self.is_known_error(name) {
                if let Some(first) = first {
                    self.catches_both(name, &first, together);
                }
                catches.push(full);
            }
        }
        (catches, is_all)
    }

    /// Says that an `except` is for an error and for a kind of it, or that one above is for this kind already.
    fn catches_both(&mut self, name: &tree::Name, first: &str, together: &[tree::Name]) {
        let full = self.handler_name(&name.text);
        let is_together = together.iter().any(|one| self.handler_name(&one.text) == first);
        let (above, below) = match self.covers(first, &full) {
            true => (first, full.as_str()),
            false => (full.as_str(), first),
        };

        let (above, below) = (said(above).to_owned(), said(below).to_owned());
        if is_together {
            let message = format!("`{above}` already includes `{below}`");
            self.wrong_type(name.span, message, "name it alone", format!("except {above}:"));
        } else if self.covers(first, &full) {
            let message = format!("`{above}` above already catches `{below}`");
            let wrong = Diagnostic::new(Kind::Error, name.span, message);
            self.found.push(wrong.or("put this one first", format!("except {below}:")));
        }
    }

    /// The errors that come to an `except`, as it has them: of those that `came` the ones for which there is none
    /// `before` it. One that is for a kind of such an error gets this kind.
    pub(super) fn arriving(
        &mut self,
        wanted: &[String],
        came: &[String],
        before: &[Handler],
    ) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for error in came {
            let is_gone = |one: &Handler| one.errors.iter().any(|name| self.covers(name, error));
            if before.iter().any(is_gone) {
                continue;
            }

            let (all, named): (Vec<_>, Vec<_>) = wanted.iter().partition(|name| *name == EVERY);
            let named = named.into_iter().filter(|name| self.may_meet(name, error)).cloned();
            let mut goes: Vec<String> = named.collect();
            if !all.is_empty() {
                goes.push(error.clone());
            }

            for name in goes {
                let is_below = self.covers(&name, error);
                let (below, above) = if is_below { (error, &name) } else { (&name, error) };
                self.error_by(below, above);
                if !found.contains(&name) {
                    found.push(name);
                }
            }
        }
        found
    }

    /// Each named error must occur on at least one path into this handler.
    pub fn check_handler(&mut self, handler: &tree::Handler, errors: &[String], came: &[String]) {
        for name in &handler.errors {
            let text = &name.text;
            let missing = if text == "Exception" {
                errors.is_empty()
            } else {
                let full = self.handler_name(text);
                !came.iter().any(|error| self.may_meet(&full, error))
            };
            let known = text == "Exception" || self.is_error_name(text) || self.generic_error(text);

            if missing && known {
                let message = format!("nothing in this `try` raises `{text}`");
                self.wrong(Kind::Error, name.span, message);
            }
        }
    }

    /// The caught object for a single named class or crate error, or text for an untyped handler.
    pub fn error_var(&mut self, handler: &tree::Handler) -> Option<(VarId, bool)> {
        let name = handler.name.as_ref()?;
        let own = match handler.errors.as_slice() {
            [only] if self.errors.contains(&self.full(&only.text)) => {
                Some(self.own_type(&self.full(&only.text)))
            }
            [only] => self.caught_type(&only.text),
            _ => None,
        };

        let is_text = own.is_none();
        let ty = own.unwrap_or(Type::Str);
        let var = self.variable(&name.text, ty, Role::Item, name.span);
        self.name_var(name, var);
        Some((var, is_text))
    }

    /// `raise error from cause`, or `raise` alone in an `except`.
    pub fn raised_line(
        &mut self,
        error: &tree::Expr,
        cause: Option<&tree::Expr>,
        span: Span,
    ) -> StmtKind {
        if matches!(error.kind, tree::ExprKind::None) {
            return self.raised_again(span);
        }

        let (error, exit) = self.raising(error);
        let is_in_handler = self.caught.last().is_some_and(|one| one.tries == self.tries.len());

        let has_cause = match cause.map(|cause| &cause.kind) {
            None => is_in_handler,
            Some(tree::ExprKind::None) => false,
            Some(kind) => {
                let known = self.caught.last().and_then(|one| one.name.as_ref());
                let is_it = matches!(kind, tree::ExprKind::Name(name) if Some(name) == known);
                if !is_it || !is_in_handler {
                    let message = "only the error that an `except` is for can be the cause";
                    self.wrong(Kind::Error, cause.map_or(span, |cause| cause.span), message);
                }

                // It counts as the cause, so that nothing else is said about it.
                true
            }
        };

        StmtKind::Raise { error, has_cause, exit }
    }

    /// `raise`, which lets the same error go on.
    fn raised_again(&mut self, span: Span) -> StmtKind {
        let Some(caught) = self.caught.last() else {
            let message = "this says no error, and stands in no `except`".to_owned();
            self.wrong_type(span, message, "say which", "raise SomeError(...)".to_owned());
            return StmtKind::Pass;
        };

        let Some(error) = caught.error.clone().filter(|_| caught.tries == self.tries.len()) else {
            let message = "nobody knows which of several errors goes on here".to_owned();
            self.wrong_type(span, message, "write one for each", "except OneError:".to_owned());
            return StmtKind::Pass;
        };
        self.forward_failure(&error, span);
        let exit = self.exit_for(std::slice::from_ref(&error), span);
        StmtKind::Again { error, exit }
    }
}
