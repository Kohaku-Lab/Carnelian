//! What happens when a value cannot be had: `or raise`, `or stop`, and calls that say neither.

use crate::check::checker::Checker;
use crate::check::values::value::known;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, ExprKind, Rescue};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

/// An `or raise` or `or stop`, while the value before it is read.
pub struct Frame {
    how: Rescue,
    /// Whether a call inside may fail, so that there is something to do.
    is_used: bool,
}

impl Checker {
    /// `value or how`. It is for every call in `value` that may fail. When there is none, it is for
    /// a value that does not count as true.
    pub fn rescued(
        &mut self,
        value: &tree::Expr,
        how: &tree::Rescue,
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        let how = match how {
            tree::Rescue::Pass => Rescue::Pass,
            tree::Rescue::Other(error) => Rescue::Other(Box::new(self.other_error(error))),
            tree::Rescue::Stop => Rescue::Stop,
        };

        self.rescues.push(Frame { how: how.clone(), is_used: false });
        let value = self.value_as(value, wanted);
        let is_used = self.rescues.pop().is_some_and(|frame| frame.is_used);

        if is_used || value.ty == Type::Broken {
            return self.passed_on(value, span);
        }
        if matches!(how, Rescue::Pass) {
            let message = "nothing here can fail, so there is nothing to pass on".to_owned();
            let write = "or raise SomeError(...)".to_owned();
            self.wrong_type(span, message, "raise an error of your own", write);
            return self.broken();
        }
        self.insisted(value, how)
    }

    /// `value` if it counts as true, and `how` otherwise.
    fn insisted(&mut self, value: Expr, how: Rescue) -> (ExprKind, Type) {
        self.once("value", value, |checker, value| {
            let condition = Box::new(checker.truth(value.clone()));
            let value = known(value);
            let (ty, span) = (value.ty.clone(), value.span);

            let no = Box::new(Expr { kind: ExprKind::Leave(how), ty: ty.clone(), span });
            let kind = ExprKind::Choice { condition, yes: Box::new(value), no };
            Expr { kind, ty, span }
        })
    }

    /// A call that may raise `raises`, with what the program says about that. `written` is how the
    /// program says the call.
    pub fn handled(&mut self, call: Expr, raises: &[String], written: &str) -> (ExprKind, Type) {
        let ty = call.ty.clone();
        let Some(frame) = self.rescues.last_mut() else {
            self.not_handled(&call, raises, written);
            return (ExprKind::Broken, ty);
        };

        frame.is_used = true;
        let how = frame.how.clone();
        match how {
            Rescue::Pass => raises.iter().for_each(|error| self.goes_on(error, call.span)),
            Rescue::Other(_) => {
                raises.iter().for_each(|error| self.can_be_cause(error, call.span));
            }
            Rescue::Stop => {}
        }

        (ExprKind::Handled { call: Box::new(call), raises: raises.to_vec(), how }, ty)
    }

    /// Says that nothing is said about a call that may fail.
    fn not_handled(&mut self, call: &Expr, raises: &[String], written: &str) {
        let message =
            format!("this may raise {}, and nothing says what happens then", list(raises));

        let wrong = Diagnostic::new(Kind::Error, call.span, message)
            .or("pass it on to the caller", format!("{written} or raise"))
            .or("raise an error of your own", format!("{written} or raise SomeError(...)"))
            .or("end the program there", format!("{written} or stop"));
        self.found.push(wrong);
    }

    /// Checks that the function says it may raise `error`.
    fn goes_on(&mut self, error: &str, span: Span) {
        if self.raises.iter().any(|one| one == error) {
            return;
        }

        if error.contains("::") {
            return self.error_without_name(error, span);
        }

        let mut raises = self.raises.clone();
        raises.push(error.to_owned());
        let message = format!("`{error}` goes to the caller, and the function does not say so");
        let wrong = Diagnostic::new(Kind::Error, span, message);
        self.found
            .push(wrong.or("say so in its first line", format!("raises {}", raises.join(", "))));
    }

    /// The error behind a `raise`.
    pub fn raising(&mut self, error: &tree::Expr) -> Expr {
        let name = match &error.kind {
            tree::ExprKind::Call { callee, .. } => match &callee.kind {
                tree::ExprKind::Name(name) if self.errors.contains(name) => name.clone(),
                _ => return self.no_error(error.span),
            },
            _ => return self.no_error(error.span),
        };
        self.goes_on(&name, error.span);

        // What is outside of the error does not speak for what is in it.
        let outside = std::mem::take(&mut self.rescues);
        self.is_raising = true;
        let made = self.value(error);
        self.rescues = outside;
        made
    }

    /// The error behind `or raise`, which is made only when something fails.
    fn other_error(&mut self, error: &tree::Expr) -> Expr {
        let made = self.raising(error);

        if made.children().iter().any(|part| part.does_something()) {
            let message = "work this out on a line of its own, before something can fail";
            self.wrong(Kind::Type, error.span, message);
        }
        made
    }

    /// Says that something is raised that is no error of the program.
    fn no_error(&mut self, span: Span) -> Expr {
        let message = "only a new error of your own can be raised".to_owned();
        self.wrong_type(span, message, "make one", "raise SomeError(...)".to_owned());
        self.broken_at(span)
    }
}

/// Names in words.
fn list(names: &[String]) -> String {
    let names: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    names.join(" or ")
}
