//! What happens when a value cannot be had: `or raise`, `or stop`, and calls that say neither.

mod sources;

use crate::check::checker::Checker;
use crate::check::declarations::{GIVEN, LEFT};
use crate::check::values::fitting::known;
use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::Shape;
use crate::program::{Exit, Expr, ExprKind, Failing, Rescue};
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

    /// Marks the innermost `or raise` / `or stop` frame as used after reporting a failing callable.
    pub fn mark_rescue_used(&mut self) {
        if let Some(frame) = self.rescues.last_mut() {
            frame.is_used = true;
        }
    }

    /// `value or how`. It is for every call in `value` that may fail. When there is none, it is for
    /// a value that does not count as true.
    pub fn rescued(
        &mut self,
        value: &tree::Expr,
        how: &tree::Rescue,
        wanted: Option<&Type>,
        (span, is_source): (Span, bool),
    ) -> (ExprKind, Type) {
        let (is_given, is_left) = (is_word(value, GIVEN), is_word(value, LEFT));
        let found = self.found.len();
        let (how, exit) = self.rescue_action(how);

        self.rescues.push(Frame { how: how.clone(), exit, is_used: false });
        self.is_source = is_source;
        let value = self.value_as(value, wanted);
        let is_used = self.rescues.pop().is_some_and(|frame| frame.is_used);

        // Something else may fail later: an item, or the end of what a `with` holds.
        let has_failing_items = is_source
            && (matches!(self.iteration(&value), Some((Shape::Fallible(..), ..)))
                || matches!(&value.ty, Type::Iterator(one) if !one.raises.is_empty())
                || self.is_reader(&value.ty));
        let ends_later = is_given
            && (self.ends_with_writing(&value.ty)
                || matches!(&value.ty, Type::Iterator(one) if !one.raises.is_empty()));
        if is_left {
            self.only_new(found);
        }

        let has_reason = is_used || has_failing_items || ends_later || is_left;
        if has_reason || value.ty == Type::Broken {
            return (value.kind, value.ty);
        }
        if matches!(how, Rescue::Pass) {
            let message = "nothing here can fail, so there is nothing to pass on".to_owned();
            let write = "or raise SomeError(...)".to_owned();
            self.wrong_type(span, message, "raise an error of your own", write);
            return self.broken();
        }
        self.insisted(value, how, exit)
    }

    /// `value` if it counts as true, and `how` otherwise.
    fn insisted(&mut self, value: Expr, how: Rescue, exit: Exit) -> (ExprKind, Type) {
        self.once("value", value, |checker, value| {
            let condition = Box::new(checker.truth(value.clone()));
            let value = known(value);
            let (ty, span) = (value.ty.clone(), value.span);

            let no = Box::new(Expr { kind: ExprKind::Leave(how, exit), ty: ty.clone(), span });
            let kind = ExprKind::Choice { condition, yes: Box::new(value), no };
            Expr { kind, ty, span }
        })
    }

    /// Iteration errors come from the next item or the release of the last handle.
    pub fn iteration_errors(&mut self, source: &tree::Expr, raises: &[String]) -> Option<Failing> {
        raises.first()?;
        if !self.rescues.is_empty() {
            let of = self.broken_at(source.span);
            return self.failures(&of, raises, &write_value(source));
        }
        self.item_errors(source, raises)
    }

    /// What happens when one of the items that `source` gives cannot be had. `or raise` behind it is for each
    /// of them, too.
    pub fn each_may_fail(&mut self, source: &tree::Expr, error: &str) -> Option<Failing> {
        self.item_errors(source, &[self.name_of(error)])
    }

    /// The handler at an iteration site covers the full set of item and close errors.
    fn item_errors(&mut self, source: &tree::Expr, raises: &[String]) -> Option<Failing> {
        let how = match &source.kind {
            tree::ExprKind::Rescue { how, .. } => how,
            _ if self.is_caught(raises) => &tree::Rescue::Pass,
            _ => {
                let of = self.broken_at(source.span);
                self.not_handled(&of, raises, &write_value(source));
                return None;
            }
        };

        let (how, exit) = match how {
            tree::Rescue::Pass => (Rescue::Pass, self.exit_for(raises, source.span)),
            tree::Rescue::Stop => (Rescue::Stop, Exit::Caller),
            tree::Rescue::Other(error) => {
                let (error, exit) = self.other_error(error);
                (Rescue::Other(Box::new(error)), exit)
            }
        };
        Some(Failing { errors: raises.to_vec(), how, exit })
    }

    /// A call that may raise `raises`, with what the program says about that. `written` is how the
    /// program says the call.
    pub fn handled(&mut self, call: Expr, raises: &[String], written: &str) -> (ExprKind, Type) {
        if raises == [crate::imports::UNIT_ERROR] && !self.stops_here() {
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
            None if is_caught => (Rescue::Pass, Exit::Caller),
            None => {
                self.not_handled(call, raises, written);
                return None;
            }
        };

        if matches!(how, Rescue::Pass) {
            exit = self.pass_call(raises, call.span, written);
        }

        Some(Failing { errors: raises.to_vec(), how, exit })
    }

    /// The caller of a callback may be a different function from the one around it.
    fn pass_call(&mut self, raises: &[String], span: Span, written: &str) -> Exit {
        let first = self.found.len();
        let exit = self.exit_for(raises, span);

        if let (Some(site), Exit::Caller) = (self.callback_site, exit) {
            let missing = raises.iter().filter(|error| !self.raises.contains(error));
            for (at, error) in (first..self.found.len()).zip(missing) {
                let call = written.to_owned();
                let errors = vec![error.clone()];
                let issue = crate::check::failing::Missing { at, span, errors, call, inner: None };
                self.missing_callbacks.entry(site).or_default().push(issue);
            }
        }
        exit
    }

    /// Whether a `try` around has an `except` for one of these errors.
    fn is_caught(&self, raises: &[String]) -> bool {
        self.tries
            .iter()
            .filter(|one| one.is_open)
            .any(|one| one.catches_all || raises.iter().any(|error| one.catches.contains(error)))
    }

    /// Says that nothing is said about a call that may fail.
    fn not_handled(&mut self, call: &Expr, raises: &[String], written: &str) {
        let message =
            format!("this may raise {}, and nothing says what happens then", list(raises));

        // Before the `as` of a `with` it stands in brackets.
        let is_held = call.span == self.with_value;
        let write = |how: &str| match is_held {
            true => format!("({written} or {how})"),
            false => format!("{written} or {how}"),
        };

        let mut wrong = Diagnostic::new(Kind::Error, call.span, message)
            .or("pass it on to the caller", write("raise"));
        if raises.iter().all(|error| self.raises.contains(error)) {
            wrong = wrong.edit(call.span, format!("({written} or raise)"));
        }
        let wrong = wrong
            .or("raise an error of your own", write("raise SomeError(...)"))
            .or("end the program there", write("stop"))
            .edit(call.span, format!("({written} or stop)"));
        self.found.push(wrong);
    }

    /// Checks that the function says it may raise `error`.
    pub fn goes_on(&mut self, error: &str, span: Span) {
        if self.raises.iter().any(|one| one == error) {
            return;
        }

        if error.contains("::") && !in_file(error) {
            return self.error_without_name(error, span);
        }

        let mut raises = self.raises.clone();
        raises.push(error.to_owned());
        let raises: Vec<&str> = raises.iter().map(|error| said(error)).collect();
        let message =
            format!("`{}` goes to the caller, and the function does not say so", said(error));
        let wrong = Diagnostic::new(Kind::Error, span, message);
        self.found
            .push(wrong.or("say so in its first line", format!("raise {}", raises.join(", "))));
    }

    /// The error behind a `raise`, and where it goes.
    pub fn raising(&mut self, error: &tree::Expr) -> (Expr, Exit) {
        let name = match &error.kind {
            tree::ExprKind::Call { callee, .. } => match &callee.kind {
                tree::ExprKind::Name(name) if self.errors.contains(&self.full(name)) => {
                    self.full(name)
                }
                _ => return self.no_error(error.span),
            },
            _ => return self.no_error(error.span),
        };

        // What is outside of the error does not speak for what is in it.
        let outside = std::mem::take(&mut self.rescues);
        self.is_raising = true;
        let made = self.value(error);
        self.rescues = outside;
        let exit = self.exit_for(&[name], error.span);
        (made, exit)
    }

    /// The error behind `or raise`, which is made only when something fails.
    fn other_error(&mut self, error: &tree::Expr) -> (Expr, Exit) {
        let (made, exit) = self.raising(error);

        if made.children().iter().any(|part| part.does_something()) {
            let message = "work this out on a line of its own, before something can fail";
            self.wrong(Kind::Type, error.span, message);
        }
        (made, exit)
    }

    /// Says that something is raised that is no error of the program.
    fn no_error(&mut self, span: Span) -> (Expr, Exit) {
        let message = "only a new error of your own can be raised".to_owned();
        self.wrong_type(span, message, "make one", "raise SomeError(...)".to_owned());
        (self.broken_at(span), Exit::Caller)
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

/// Names in words.
fn list(names: &[String]) -> String {
    let names: Vec<String> = names.iter().map(|name| format!("`{}`", said(name))).collect();
    names.join(" or ")
}
