//! What happens when a value cannot be had: `or raise`, `or stop`, and calls that say neither.

mod fallback;
mod going_on;
mod passing;
mod sources;
pub use going_on::FirstLine;

use crate::check::checker::Checker;
use crate::check::declarations::{GIVEN, LEFT};
use crate::check::failing::CallbackIssue;
use crate::diagnostics::{Diagnostic, Edit, Kind};
use crate::imports::{Shape, UNIT_ERROR};
use crate::program::{ErrorValue, Exit, Expr, ExprKind, Failing, Rescue};
use crate::source::Span;
use crate::syntax::{tree, write_value};
use crate::types::{in_file, said, Type};

/// An `or raise` or `or stop`, while the value before it is read.
pub struct Frame {
    how: Rescue,
    /// Where another error goes.
    exit: Exit,
    /// Whether a call inside may fail, so that there is something to do.
    is_used: bool,
}

impl Checker {
    /// Whether the error is consumed directly by `or stop`.
    pub fn stops_here(&self) -> bool {
        self.rescues.last().is_some_and(|frame| matches!(frame.how, Rescue::Stop))
    }

    /// Whether the nearest handler consumes the failure without asking for its payload.
    pub fn ignores_error(&self, name: &str) -> bool {
        if let Some(frame) = self.rescues.last() {
            return matches!((&frame.how, frame.exit), (Rescue::Pass, Exit::Try(_)));
        }
        self.catching_site(name).is_some_and(|at| {
            let handler = &self.tries[at];
            handler.ignores_error
                && !handler.catches.iter().any(|caught| caught == name)
                && !self.tries[at + 1..].iter().any(|inner| inner.has_finally)
        })
    }

    /// Marks the innermost `or raise` / `or stop` frame as used after reporting a failing callable.
    pub fn mark_rescue_used(&mut self) {
        if let Some(frame) = self.rescues.last_mut() {
            frame.is_used = true;
        }
    }

    /// An error handler covers failures, leaving any successful result intact.
    pub fn rescued(
        &mut self,
        value: &tree::Expr,
        how: &tree::Rescue,
        wanted: Option<&Type>,
        (span, is_source): (Span, bool),
    ) -> (ExprKind, Type) {
        let (is_given, is_left) = (is_word(value, GIVEN), is_word(value, LEFT));
        let found = self.found.len();
        let (left, written) = (value, how);
        if matches!(how, tree::Rescue::Fallback(None)) && self.discarded != Some(span) {
            let message = "`pass` is not a value; put `fallback pass` on its own line";
            self.wrong(Kind::Type, span, message);
            return self.broken();
        }

        let (how, exit) = self.rescue_action(how);

        self.rescues.push(Frame { how, exit, is_used: false });
        self.is_source = is_source;
        let value = self.value_as(value, wanted);
        let is_used = self.rescues.pop().is_some_and(|frame| frame.is_used);

        if let tree::Rescue::Fallback(other) = written {
            return self.fallback(left, value, other.as_deref(), wanted, is_used);
        }

        // Something else may fail later: an item, or the end of what a `with` holds.
        let has_failing_items = is_source
            && (matches!(self.iteration(&value), Some((Shape::Fallible(..), ..)))
                || value.ty.is_fallible_iterator()
                || self.is_reader(&value.ty));
        let ends_later =
            is_given && (self.ends_with_writing(&value.ty) || value.ty.is_fallible_iterator());
        if is_left {
            self.only_new(found);
        }

        let has_reason = is_used || has_failing_items || ends_later || is_left;
        if has_reason || value.ty == Type::Broken {
            return (value.kind, value.ty);
        }
        self.no_failure(left, &value.ty, written, span);
        self.broken()
    }

    /// What happens when one of the items that `source` gives cannot be had. `or raise` behind it is for each
    /// of them, too.
    pub fn each_may_fail(&mut self, source: &tree::Expr, error: &str) -> Option<Failing> {
        self.item_errors(source, &[self.name_of(error)])
    }

    /// What a program says for the errors of the items and of the end of a walk.
    pub(super) fn item_errors(
        &mut self,
        source: &tree::Expr,
        raises: &[String],
    ) -> Option<Failing> {
        let how = match &source.kind {
            tree::ExprKind::Rescue { how, .. } if !matches!(how, tree::Rescue::Fallback(_)) => how,
            _ if self.own_source.python => &tree::Rescue::Stop,
            _ if self.is_caught(raises) => &tree::Rescue::Pass,
            _ => {
                let of = self.broken_at(source.span);
                self.not_handled(&of, raises, &write_value(source));
                return None;
            }
        };

        let (how, exit) = match how {
            tree::Rescue::Pass => {
                let explicit = matches!(source.kind, tree::ExprKind::Rescue { .. });
                (Rescue::Pass, self.error_exit(raises, source.span, explicit))
            }
            how => self.rescue_action(how),
        };
        Some(Failing { errors: raises.to_vec(), how, exit })
    }

    /// A call that may raise `raises`, with what the program says about that. `written` is how the
    /// program says the call.
    pub fn handled(&mut self, call: Expr, raises: &[String], written: &str) -> (ExprKind, Type) {
        if (raises == [UNIT_ERROR] || raises == [crate::imports::PANIC_ERROR]) && !self.stops_here()
        {
            self.mark_rescue_used();
            let message = "this Rust call can fail but gives no error to pass on".to_owned();
            self.wrong_type(call.span, message, "stop there", format!("{written} or stop"));
            return self.broken();
        }

        let ty = call.ty.clone();
        let Some(Failing { how, exit, errors }) = self.failures(&call, raises, written) else {
            return (ExprKind::Broken, ty);
        };
        (ExprKind::Handled { call: Box::new(call), raises: errors, how, exit }, ty)
    }

    /// The handler for a call or for a walk inside an expression.
    pub fn failures(&mut self, call: &Expr, raises: &[String], written: &str) -> Option<Failing> {
        let is_caught = self.is_caught(raises);
        let (how, mut exit) = match self.rescues.last_mut() {
            Some(frame) => {
                frame.is_used = true;
                (frame.how.clone(), frame.exit)
            }

            // An `except` below says what happens.
            None if self.own_source.python => (Rescue::Stop, Exit::Caller),
            None if is_caught => (Rescue::Pass, Exit::Caller),
            None => {
                self.not_handled(call, raises, written);
                return None;
            }
        };

        if matches!(how, Rescue::Pass) {
            exit = self.pass_call(raises, call, written);
        }

        Some(Failing { errors: raises.to_vec(), how, exit })
    }

    /// Passes the errors of a call on, or notes them until the type of the callback is known.
    fn pass_call(&mut self, raises: &[String], value: &Expr, written: &str) -> Exit {
        let span = value.span;
        let first = self.found.len();
        let explicit = !self.rescues.is_empty();
        let exit = self.error_exit(raises, span, explicit);
        if !explicit && matches!(exit, Exit::Try(_)) && self.found.len() > first {
            self.suggest_pass(value, written);
        }

        if let (Some(site), Exit::Caller) = (self.callback_site, exit) {
            let is_said = |error: &&String| self.raises.iter().any(|one| self.covers(one, error));
            let missing: Vec<_> = raises.iter().filter(|error| !is_said(error)).collect();
            for (at, error) in (first..self.found.len()).zip(missing) {
                let call = written.to_owned();
                let errors = vec![error.clone()];
                let issue = CallbackIssue { at, span, errors, call, inner: None };
                self.callback_issues.entry(site).or_default().push(issue);
            }
        }
        exit
    }

    /// Whether a `try` around has an `except` for one of these errors.
    fn is_caught(&self, raises: &[String]) -> bool {
        if self.in_generator() {
            return true;
        }
        self.tries.iter().filter(|one| one.is_open).any(|one| {
            let meets = |error: &String| one.catches.iter().any(|name| self.may_meet(name, error));
            one.catches_all || raises.iter().any(meets)
        })
    }

    /// Checks that the function says it may raise `error`.
    pub fn goes_on(&mut self, error: &str, span: Span) {
        if let Some(declared) = self.raises.iter().find(|one| self.covers(one, error)).cloned() {
            return self.error_by(error, &declared);
        }

        if self.in_generator() {
            self.raises.push(error.to_owned());
            return;
        }
        if error.contains("::")
            && !in_file(error)
            && crate::types::builtins::family(error).is_none()
        {
            return self.error_without_name(error, span);
        }

        // One that is declared may be a kind of this one, which then says it all.
        let mut raises = self.raises.clone();
        raises.retain(|one| !self.covers(error, one));
        raises.push(error.to_owned());
        let raises: Vec<&str> = raises.iter().map(|error| said(error)).collect();
        let message =
            format!("`{}` goes to the caller, and the function does not say so", said(error));
        let wrong = Diagnostic::new(Kind::Error, span, message);
        let wrong = wrong.or("say so in its first line", format!("raise {}", raises.join(", ")));
        let edit = self.also_raises(&[error.to_owned()]);
        self.found.push(wrong.edit(edit.map(|changes| Edit { changes, keeps: true })));
    }

    /// The member of the Exception family represented by an expression's static type.
    pub fn exception_name(&self, ty: &Type) -> Option<String> {
        match ty {
            Type::Class(name, _) if name.is_error => Some(name.path.clone()),
            Type::Rust(one) => {
                let by_path =
                    |name: &&str| crate::types::builtins::error_path(name) == Some(&one.path);
                if let Some(name) = crate::types::builtins::ERRORS.into_iter().find(by_path) {
                    return Some(name.to_owned());
                }
                self.has_rust_trait(ty, "std::error::Error").then(|| self.name_of(&one.path))
            }
            _ => None,
        }
    }

    /// An error or a cause, evaluated independently of the surrounding rescue.
    pub fn error_value(&mut self, written: &tree::Expr, word: &str) -> Option<ErrorValue> {
        let outside = std::mem::take(&mut self.rescues);
        let value = match written.name() {
            Some(name)
                if !self.names.contains_key(name) && self.errors.contains(&self.full(name)) =>
            {
                let kind =
                    tree::ExprKind::Call { callee: Box::new(written.clone()), args: Vec::new() };
                self.value(&tree::Expr { kind, span: written.span })
            }
            _ => self.value(written),
        };

        self.rescues = outside;
        let name = self.exception_name(&value.ty);

        if name.is_none() && value.ty != Type::Broken {
            let message = format!("`{word}` needs an error, and this is {}", value.ty);
            let write = format!("{word} SomeError(...)");
            self.wrong_type(written.span, message, "give it an error", write);
        }
        Some(ErrorValue { value, name: name? })
    }

    /// The replacement expression runs only on the failure edge.
    fn other_error(&mut self, error: &tree::Expr) -> (Rescue, Exit) {
        let Some(mut value) = self.error_value(error, "raise") else {
            return (Rescue::Stop, Exit::Caller);
        };
        let exit = self.sent_error(&mut value, false, true);
        (Rescue::Other(Box::new(value)), exit)
    }
}

/// Whether a value is a call of one of the words that stand for a part of a `with`.
fn is_word(value: &tree::Expr, word: &str) -> bool {
    match &value.kind {
        tree::ExprKind::Call { callee, .. } => {
            matches!(&callee.kind, tree::ExprKind::Name(name) if name == word)
        }
        _ => false,
    }
}
