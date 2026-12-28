//! Values: what each is, and whether it fits where it stands.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// A value with its type.
    pub fn value(&mut self, value: &tree::Expr) -> Expr {
        let span = value.span;

        let (kind, ty) = match &value.kind {
            tree::ExprKind::Int(digits) => self.int(digits, span),
            tree::ExprKind::Name(name) => self.name(name, span),
            tree::ExprKind::Negate(inner) => self.negated(inner, span),
            tree::ExprKind::Binary { op, left, right } => self.arithmetic(*op, left, right),
            tree::ExprKind::Call { callee, args } => self.call(callee, args, span),
        };

        Expr { kind, ty, span }
    }

    /// The number these digits write, which may have a `-` before them.
    fn int(&mut self, digits: &str, span: Span) -> (ExprKind, Type) {
        if let Ok(number) = digits.parse() {
            return (ExprKind::Int(number), Type::Int);
        }

        let (least, most) = (i64::MIN, i64::MAX);
        let message = format!("this does not fit into int, which goes from {least} to {most}");
        self.wrong(Kind::Type, span, message);
        self.broken()
    }

    /// The value a name stands for.
    fn name(&mut self, name: &str, span: Span) -> (ExprKind, Type) {
        if let Some(ty) = self.locals.get(name) {
            return (ExprKind::Local(name.to_owned()), ty.clone());
        }

        if self.heads.contains_key(name) {
            let message = format!("`{name}` is a function, and here a value is needed");
            self.wrong_type(span, message, "call it", format!("{name}(...)"));
        } else {
            let known = self.locals.clone();
            let message = format!("there is no `{name}` here");
            self.unknown(span, message, name, known.keys().map(String::as_str));
        }
        self.broken()
    }

    /// A value with a `-` before it. The sign of a number belongs to its digits.
    fn negated(&mut self, inner: &tree::Expr, span: Span) -> (ExprKind, Type) {
        if let tree::ExprKind::Int(digits) = &inner.kind {
            return self.int(&format!("-{digits}"), span);
        }

        let inner = self.number(inner, "-");
        (ExprKind::Negate(Box::new(inner)), Type::Int)
    }

    /// Two values with an operator between them.
    fn arithmetic(
        &mut self,
        op: tree::Op,
        left: &tree::Expr,
        right: &tree::Expr,
    ) -> (ExprKind, Type) {
        let left = Box::new(self.number(left, op.mark()));
        let right = Box::new(self.number(right, op.mark()));

        (ExprKind::Arithmetic { op, left, right }, Type::Int)
    }

    /// A value that has to be a number, because `mark` works with it.
    fn number(&mut self, value: &tree::Expr, mark: &str) -> Expr {
        let value = self.value(value);

        if !Type::Int.takes(&value.ty) {
            let message = format!("`{mark}` works with int, and this is {}", value.ty);
            self.wrong(Kind::Type, value.span, message);
        }

        value
    }

    /// What stands for a value that is wrong.
    pub fn broken(&self) -> (ExprKind, Type) {
        (ExprKind::Broken, Type::Broken)
    }
}
