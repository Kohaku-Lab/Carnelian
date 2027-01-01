//! What an `except` knows of the error that came, and what it can do with it.

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Cause, Handler, Role, StmtKind, VarId};
use crate::source::Span;
use crate::syntax::{tree, write_value};
use crate::types::{said, Type};

/// The name that stands for every error.
pub const EVERY: &str = "Exception";

/// The error that the lines at hand are for.
pub struct Caught {
    /// Which error it is, if it can only be one.
    pub error: Option<String>,
    /// How many `try` there were around these lines.
    pub tries: usize,
}

impl Checker {
    /// The errors that these are for, and whether one is for all of them.
    pub(super) fn catches(&mut self, handlers: &[tree::Handler]) -> (Vec<String>, bool) {
        let mut catches: Vec<String> = Vec::new();
        let (mut is_all, mut is_python) = (false, false);

        let names =
            handlers.iter().flat_map(|one| one.errors.iter().map(|name| (name, &one.errors)));
        for (name, together) in names {
            let full = self.handler_name(&name.text);
            let first = catches.iter().find(|one| self.may_meet(one, &full) && **one != full);
            let first = first.cloned();

            if self.python_error(&name.text).is_some() {
                // Which errors it is for is said once they are known.
                is_python = true;
            } else if is_all || catches.contains(&full) {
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
        (catches, is_all || is_python)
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
    pub(super) fn left_over(&self, came: &[String], before: &[Handler]) -> Vec<String> {
        let is_for =
            |one: &Handler, error: &String| one.errors.iter().any(|name| self.covers(name, error));
        let is_left = |error: &&String| !before.iter().any(|one| is_for(one, error));
        came.iter().filter(is_left).cloned().collect()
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
        for error in &self.left_over(came, before) {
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
    /// `left` came and has no `except` before this one.
    pub fn check_handler(
        &mut self,
        handler: &tree::Handler,
        errors: &[String],
        came: &[String],
        left: &[String],
    ) {
        let is_python = |name: &&tree::Name| self.python_error(&name.text).is_some();
        let python = handler.errors.iter().find(is_python).cloned();
        for name in &handler.errors {
            let text = &name.text;
            if self.python_error(text).is_some() {
                continue;
            }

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

        // One line names them all.
        if let Some(name) = python {
            let above = self.python_error(&name.text);
            let is_gone = came.iter().any(|one| self.kind_in_python(one) == above);
            let is_left = left.iter().any(|one| self.kind_in_python(one) == above);
            if is_gone && !is_left && handler.errors.len() == 1 {
                let message = format!("an `except` above is for `{}` already", name.text);
                self.wrong(Kind::Error, name.span, message);
                return;
            }
            self.names_kinds(handler, &name, left);
        }
    }

    /// Says which errors come to an `except` that names one of Python, with the edit that names them.
    fn names_kinds(&mut self, handler: &tree::Handler, at: &tree::Name, left: &[String]) {
        let mut named: Vec<String> = Vec::new();
        for name in &handler.errors {
            match self.python_error(&name.text) {
                Some(above) => {
                    let kinds = left.iter().filter(|one| self.kind_in_python(one) == Some(above));
                    named.extend(kinds.cloned());
                }
                None => named.push(self.handler_name(&name.text)),
            }
        }

        // One that includes another stands for both.
        let is_first = |at: usize| !named[..at].contains(&named[at]);
        let is_inside = |one: &String| named.iter().any(|all| all != one && self.covers(all, one));
        let all: Vec<&str> = (0..named.len())
            .filter(|at| is_first(*at) && !is_inside(&named[*at]))
            .map(|at| said(&named[at]))
            .collect();

        let above = &at.text;
        let (Some(first), Some(last), false) =
            (handler.errors.first(), handler.errors.last(), all.is_empty())
        else {
            let message =
                format!("no kind of `{above}` comes here; what stops the program is not caught");
            self.wrong(Kind::Error, at.span, message);
            return;
        };

        // Brackets stand around several, and around nothing else.
        let text = &self.own_source.text;
        let (mut start, mut end) = (first.span.start, last.span.end);
        let before = text[..start].trim_end();
        if handler.errors.len() > 1 && before.ends_with('(') {
            start = before.len() - 1;
            end += text[end..].find(')').map_or(0, |at| at + 1);
        }
        let several = format!("({})", all.join(", "));
        let all = if all.len() > 1 { several } else { all.join("") };

        let message =
            format!("`{above}` is one of Python, and an `except` names each error that comes");
        let wrong = Diagnostic::new(Kind::Error, at.span, message);
        let wrong = wrong.or("name what comes here", format!("except {all}:"));
        self.found.push(wrong.other(Span::new(start, end), all));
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

        let Some(error) = error else { return StmtKind::Pass };
        if matches!(cause, Cause::Given(_) | Cause::Clear)
            && matches!(error.value.ty, Type::Rust(_))
        {
            let value = write_value(written);
            let why = format!("`{}` comes from Rust and cannot yet carry a cause", error.name);
            let other = format!("raise Mine(\"…\") from {value}");
            let wrong = Diagnostic::new(Kind::Type, span, why);
            self.found.push(
                wrong.or("use it as the cause", other).or("omit `from`", format!("raise {value}")),
            );
        }

        let exit = self.raised_exit(&error);
        StmtKind::Raise { error, cause, exit }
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
