//! Values.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper};
use crate::lower::names::name;
use crate::program::{self, ExprKind, Op};
use crate::source::Span;

impl Lowerer<'_> {
    /// A value.
    pub fn value(&mut self, value: &program::Expr) -> Expr {
        match &value.kind {
            ExprKind::Int(number) => Expr::Int(*number),
            ExprKind::Local(local) => Expr::Name(name(local)),

            ExprKind::Negate(inner) => {
                let inner = self.value(inner);
                self.fits(method(inner, "checked_neg", vec![]), value.span)
            }
            ExprKind::Arithmetic { op, left, right } => {
                let (left, right) = (self.value(left), self.value(right));
                self.fits(method(left, checked(*op), vec![right]), value.span)
            }

            ExprKind::Call { function, args } => {
                let args = args.iter().map(|one| self.value(one)).collect();
                Expr::Call { function: name(function), args }
            }

            ExprKind::Broken => unreachable!("a program with a mistake is not lowered"),
        }
    }

    /// The number in an `Option`, with a stop that names the line when there is none.
    fn fits(&mut self, number: Expr, span: Span) -> Expr {
        self.helpers.insert(Helper::Fits);

        let line = self.file.place(span.start).line;
        Expr::Help { helper: Helper::Fits, args: vec![number, Expr::Int(line as i64)] }
    }
}

/// The method that gives `None` when the result does not fit.
fn checked(op: Op) -> &'static str {
    match op {
        Op::Add => "checked_add",
        Op::Subtract => "checked_sub",
        Op::Multiply => "checked_mul",
    }
}

/// `on.name(args)`.
fn method(on: Expr, name: &'static str, args: Vec<Expr>) -> Expr {
    Expr::Method { on: Box::new(on), name, args }
}
