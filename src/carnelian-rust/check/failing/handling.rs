//! What an `except` knows of the error that came, and what it can do with it.

use std::collections::BTreeSet;

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Cause, Handler, Role, StmtKind, VarId};
use crate::source::Span;
use crate::syntax::{tree, write_value};
use crate::types::builtins::ROOT_ERROR;
use crate::types::{said, Type};

/// The name that stands for every error.
pub const EVERY: &str = "Exception";

/// The errors that can arrive in the current handler.
pub struct Caught {
    pub errors: Vec<String>,
    pub open: bool,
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
            } else if full == ROOT_ERROR {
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

    /// Those of the errors that `came` for which there is no `except` `before`.
    fn left_over(&self, came: &[String], before: &[Handler]) -> Vec<String> {
        let is_for =
            |one: &Handler, error: &String| one.errors.iter().any(|name| self.covers(name, error));
        let is_left = |error: &&String| !before.iter().any(|one| is_for(one, error));
        came.iter().filter(is_left).cloned().collect()
    }

    /// The possible error types at an `except`, after the preceding handlers.
    pub(super) fn arriving(
        &mut self,
        wanted: &[String],
        came: &[String],
        before: &[Handler],
    ) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for error in &self.left_over(came, before) {
            for name in wanted {
                if !self.may_meet(name, error) {
                    continue;
                }
                let name = if name == ROOT_ERROR { error } else { name };
                let (below, above) =
                    if self.covers(name, error) { (error, name) } else { (name, error) };
                self.error_by(below, above);
                if !found.contains(name) {
                    found.push(name.clone());
                }
            }
        }
        found
    }

    /// Each named error must occur on at least one path into this handler.
    pub fn check_handler(&mut self, handler: &tree::Handler, errors: &[String], came: &[String]) {
        for name in &handler.errors {
            let text = &name.text;
            let full = self.handler_name(text);
            let missing = if full == ROOT_ERROR {
                errors.is_empty()
            } else {
                !came.iter().any(|error| self.may_meet(&full, error))
            };

            if !missing && !errors.iter().any(|error| self.may_meet(&full, error)) {
                let message = format!("an `except` above is for `{text}` already");
                if !self.found.iter().any(|one| one.span == name.span) {
                    self.wrong(Kind::Error, name.span, message);
                }
            } else if missing && (self.is_error_name(text) || self.generic_error(text)) {
                let message = format!("nothing in this `try` raises `{text}`");
                self.wrong(Kind::Error, name.span, message);
            }
        }
    }

    /// The type of each error that can arrive at an `except`, including imported payloads.
    pub fn error_type(&self, name: &str) -> Option<Type> {
        if self.errors.contains(name) {
            return Some(self.own_type(name));
        }
        self.caught_type(name)
    }

    /// One concrete value, or the common error carrier with its known alternatives.
    pub fn error_var(
        &mut self,
        handler: &tree::Handler,
        errors: &[String],
        borrowed: &[(String, Type)],
    ) -> Option<(VarId, bool)> {
        let name = handler.name.as_ref()?;
        if let ([_], [(_, ty)]) = (errors, borrowed) {
            return Some(self.borrowed_error(name, ty));
        }

        let open = handler.errors.iter().any(|name| name.text == EVERY);
        let rust = |one: &str| matches!(self.error_type(one), Some(Type::Rust(_)));
        let carrier = errors.len() > 1 || open && errors.first().is_some_and(|key| rust(key));
        let ty = match errors {
            [one] if !carrier => self.error_type(one).unwrap_or(Type::Broken),
            [] => Type::Broken,
            _ => {
                let members = errors.iter().filter_map(|one| self.error_type(one)).collect();
                Type::Class(self.class_names[ROOT_ERROR].clone(), members)
            }
        };

        let var = self.variable(&name.text, ty, Role::Item, name.span);
        self.name_var(name, var);
        Some((var, carrier))
    }

    /// A possible error subtype seen by an `isinstance` test or a class pattern.
    pub fn test_error(&mut self, subject: &Type, target: &Type, span: Span) -> bool {
        let Some(name) = self.exception_name(target) else { return false };
        let Some(base) = subject.key() else { return false };
        if !self.covers(base, &name) {
            return false;
        }

        if let Some(types) = subject.alternatives() {
            let possible =
                |ty| self.exception_name(ty).is_some_and(|one| self.may_meet(&one, &name));
            if !types.iter().any(possible) {
                return false;
            }
            if types.contains(target) {
                self.union_tests.insert(span.start, (types.to_vec(), vec![target.clone()]));
            }
        }

        self.error_by(&name, base);
        self.kinds.tests.insert(span.start, target.clone());
        true
    }

    /// The concrete type proved by a test, including a final remaining alternative.
    pub fn narrowed_error(
        &self,
        source: &Type,
        positive: Option<&Type>,
        excluded: &BTreeSet<Type>,
    ) -> Option<Type> {
        let Type::Class(name, _) = source else { return None };
        if !name.is_error {
            return None;
        }
        if let Some(ty) = positive {
            return (ty != source).then(|| ty.clone());
        }

        if excluded.is_empty() {
            return None;
        }
        let mut left = source.alternatives()?.iter().filter(|ty| !excluded.contains(*ty));
        let first = left.next()?;
        left.next().is_none().then(|| first.clone())
    }

    /// `raise error from cause`, or `raise` alone in an `except`.
    pub fn raised_line(
        &mut self,
        error: Option<&tree::Expr>,
        cause: Option<&tree::Expr>,
        span: Span,
    ) -> StmtKind {
        let Some(written) = error else { return self.raised_again(span) };
        let error = self.error_value(written, "raise");

        let cause = match cause {
            Some(one) if matches!(one.kind, tree::ExprKind::None) => Cause::Clear,
            Some(one) => match self.error_value(one, "from") {
                Some(one) => Cause::Given(Box::new(one)),
                None => return StmtKind::Pass,
            },
            None if !self.caught.is_empty() => Cause::Caught,
            None => Cause::Keep,
        };

        let Some(mut error) = error else { return StmtKind::Pass };
        let replace = matches!(cause, Cause::Given(_) | Cause::Clear);
        let exit = self.sent_error(&mut error, replace, false);
        if replace && error.value.ty.error_family().is_none() {
            if let Some(rust) = self.rust_cause_target(&error.value.ty) {
                self.no_cause(&rust, written, span);
            }
        }

        StmtKind::Raise { error, cause, exit }
    }

    /// A concrete error in a family that cannot store a replacement cause.
    fn rust_cause_target(&self, ty: &Type) -> Option<String> {
        match ty {
            Type::Rust(_) => self.exception_name(ty),
            Type::Class(name, members) if name.path == ROOT_ERROR => {
                members.iter().find_map(|one| self.rust_cause_target(one))
            }
            _ => None,
        }
    }

    /// The possible repairs when a concrete Rust result cannot store the supplied cause.
    fn no_cause(&mut self, rust: &str, written: &tree::Expr, span: Span) {
        let value = write_value(written);
        let why = format!("`{rust}` comes from Rust and cannot yet carry a cause");
        let other = format!("raise Mine(\"…\") from {value}");
        let wrong = Diagnostic::new(Kind::Type, span, why);
        self.found.push(
            wrong.or("use it as the cause", other).or("omit `from`", format!("raise {value}")),
        );
    }

    /// `raise`, which lets the same error go on.
    fn raised_again(&mut self, span: Span) -> StmtKind {
        let Some(caught) = self.caught.last() else {
            let message = "this says no error, and stands in no `except`".to_owned();
            self.wrong_type(span, message, "say which", "raise SomeError(...)".to_owned());
            return StmtKind::Pass;
        };

        let (errors, open) = (caught.errors.clone(), caught.open);
        if errors.is_empty() {
            return StmtKind::Pass;
        }
        for one in &errors {
            self.forward_failure(one, span);
        }

        let exit = self.exit_for(&errors, span);
        if open {
            self.destination(exit, &errors, true, span);
        }
        StmtKind::Again { errors, exit }
    }
}
