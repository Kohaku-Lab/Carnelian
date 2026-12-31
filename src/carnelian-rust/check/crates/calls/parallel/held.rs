//! The borrowed source and the concrete callback of a lazy parallel operation.

use crate::check::checker::Checker;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::types::Type;

/// An unnamed owner underneath one or more retaining adapters.
pub(super) fn temporary(value: &Expr) -> Option<Span> {
    match &value.kind {
        ExprKind::Give(of) | ExprKind::Known(of) => temporary(of),
        ExprKind::Rust(call) => call.temporary,
        _ => None,
    }
}

impl Checker {
    /// Workers return data, not handles that belong to the calling thread.
    pub(super) fn parallel_return(&mut self, arg: &Expr) {
        let Type::Function(closure) = &arg.ty else { return };
        if !super::adapters::shareable(&closure.gives) || closure.gives.can_change() {
            let why = "the result of this callback cannot be sent between threads";
            self.wrong_type(arg.span, why.into(), "return plain data", "lambda x: x.score".into());
        }
    }

    /// A retained mapping needs a concrete callback with visible captures.
    pub(super) fn need_inline_callback(&mut self, arg: &Expr) {
        if arg.ty == Type::Broken {
            return;
        }
        let why = "a parallel mapping needs a callback whose captures can be checked here";
        self.wrong_type(arg.span, why.into(), "pass a lambda", "lambda x: f(x)".into());
    }
}
