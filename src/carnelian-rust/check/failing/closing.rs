//! What the manager of a `with` may observe as the block ends.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, ExprKind, Mode, Param};
use crate::source::Span;
use crate::syntax::tree::{Function, Passing, TypeForm};
use crate::types::Type;

/// The two declarations with which cleanup can run.
const SHORT: &str = "def __exit__(mutable self):";
/// The declaration that asks about the exit.
const LONG: &str = "def __exit__(mutable self, failed: bool, error: Exception | None):";

impl Checker {
    /// Only the borrowed error parameter of this method can name `Exception`.
    pub fn exit_parameters(&mut self, method: &Function) -> Vec<Param> {
        let mut written = method.params.clone();
        let mut error = None;
        for (at, param) in written.iter_mut().enumerate() {
            let ty = &mut param.ty;
            if ty.name.text == "Exception" && matches!(ty.form, TypeForm::Named) {
                ty.name.text = "str".to_owned();
                error = Some(at);
            }
        }

        let mut params = self.params(&written, "parameters", false);
        if let Some(at) = error {
            let ty = Type::exception();
            params[at].ty = if written[at].ty.or_none { ty.or_none() } else { ty };
        }
        params
    }

    /// The two additional arguments occur together, in the order `failed, error`.
    pub fn exit_signature(&mut self, method: &Function, head: &Head) {
        let span = method.name.span;
        let valid = match head.params.as_slice() {
            [] => true,
            [flag, error] => flag.ty == Type::Bool && error.ty == Type::exception().or_none(),
            _ => false,
        };
        let ordinary = method.params.iter().all(|p| {
            p.default.is_none()
                && p.passing == Passing::Either
                && p.mode == Mode::Read
                && !p.ty.is_own
                && !p.ty.is_view
        });

        if !valid
            || !ordinary
            || head.is_async
            || !head.generics.is_empty()
            || head.receiver != Some(Mode::Mutable)
        {
            let why = "`__exit__` takes either no arguments after self or both failed and error";
            let wrong = Diagnostic::new(Kind::Type, span, why);
            self.found.push(wrong.or("just close", SHORT).or("read the exit", LONG));
        }

        if head.gives != Type::None {
            let message = "`__exit__` returns nothing; handle the error with `except`";
            self.wrong(Kind::Type, span, message);
        }

        for name in &method.raises {
            if self.is_taken_error(&name.text) {
                let why = "a cleanup error must keep the earlier error".to_owned();
                self.wrong_type(
                    name.span,
                    why,
                    "raise a class of your own",
                    "or raise CloseError(...)".to_owned(),
                );
            }
        }
    }

    /// A borrowed exception may only be named, checked for None or shown.
    pub fn check_exit_borrows(&mut self, lines: &[crate::program::Stmt]) {
        use crate::types::builtins::Function;
        for line in lines {
            for value in line.values() {
                value.walk(&mut |expr| {
                    if matches!(
                        &expr.kind,
                        ExprKind::IsNone { .. }
                            | ExprKind::Known(_)
                            | ExprKind::Builtin { function: Function::Str, .. }
                    ) {
                        return;
                    }

                    if let Some(error) =
                        expr.children().iter().find(|child| child.ty.is_exception())
                    {
                        let message = "the error belongs to the caller".to_owned();
                        self.wrong_type(
                            error.span,
                            message,
                            "keep the message instead",
                            "str(error)".to_owned(),
                        );
                    }
                });
            }

            for block in line.blocks() {
                self.check_exit_borrows(block);
            }
        }
    }

    /// An implicit call with the exit arguments supplied when the scope closes.
    pub fn exit_call(&mut self, of: Expr, head: Head, span: Span) -> (ExprKind, Type) {
        let Some(mut call) = self.special(&of, "__exit__", vec![], span) else {
            return self.broken();
        };
        if let ExprKind::CallMethod { name, .. } = &mut call.kind {
            if head.params.len() == 2 {
                *name = crate::program::ON_EXIT.to_owned();
            }
        }
        if head.raises.is_empty() {
            return (call.kind, call.ty);
        }

        let exit = self.exit_for(&head.raises, span);
        let kind = ExprKind::Handled {
            call: Box::new(call),
            raises: head.raises,
            how: crate::program::Rescue::Pass,
            exit,
        };
        (kind, Type::None)
    }
}
