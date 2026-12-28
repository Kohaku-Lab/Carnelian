//! Any value.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// A value with its type.
    pub fn value(&mut self, value: &tree::Expr) -> Expr {
        self.value_as(value, None)
    }

    /// A value that has to be of type `wanted`. `differs` says what is wrong when it is another.
    pub fn expected(
        &mut self,
        value: &tree::Expr,
        wanted: &Type,
        differs: impl FnOnce(&Type) -> String,
    ) -> Expr {
        let value = fitted(self.value_as(value, Some(wanted)), wanted);

        if !wanted.takes(&value.ty) {
            self.wrong(Kind::Type, value.span, differs(&value.ty));
        }
        value
    }

    /// A value with its type, where `wanted` tells an empty list what it holds.
    pub fn value_as(&mut self, value: &tree::Expr, wanted: Option<&Type>) -> Expr {
        let span = value.span;

        let (kind, ty) = match &value.kind {
            tree::ExprKind::Int(digits) => self.int(digits, span),
            tree::ExprKind::Float(digits) => self.float(digits, span),
            tree::ExprKind::Text(text) => (ExprKind::Text(text.clone()), Type::Str),
            tree::ExprKind::Bool(one) => (ExprKind::Bool(*one), Type::Bool),
            tree::ExprKind::Name(name) => self.name(name, span),

            tree::ExprKind::Negate(inner) => self.negated(inner, span),
            tree::ExprKind::Binary { op, left, right } => self.binary(*op, left, right, span),
            tree::ExprKind::Not(_) => {
                let not = self.condition(value);
                (not.kind, not.ty)
            }
            tree::ExprKind::Logic { op, left, right } => self.logic(*op, left, right, wanted),
            tree::ExprKind::Compare { first, rest } => self.compared(first, rest, span),
            tree::ExprKind::Choice { condition, yes, no } => {
                self.choice(condition, yes, no, wanted)
            }
            tree::ExprKind::Rescue { value, how } => self.rescued(value, how, wanted, span),

            tree::ExprKind::Call { .. } => self.call(value),
            tree::ExprKind::Attribute { of, name } => self.field(of, name),

            tree::ExprKind::Index { of, at } => self.index(of, at),
            tree::ExprKind::Slice { of, from, to } => self.slice(of, from, to),
            tree::ExprKind::List(items) => self.list(items, wanted, span),
            tree::ExprKind::Dict(entries) => self.dict(entries, wanted, span),
            tree::ExprKind::Comprehension(one) | tree::ExprKind::Generator(one) => {
                self.comprehension(one, wanted, span)
            }
            tree::ExprKind::DictComprehension(one) => self.dict_comprehension(one, wanted, span),
            tree::ExprKind::Format(parts) => self.formatted(parts),

            tree::ExprKind::Lambda(_) => {
                self.wrong(Kind::Type, span, "a `lambda` can only be the `key` of a sort");
                self.broken()
            }
        };

        Expr { kind, ty, span }
    }

    /// What stands for a value that is wrong.
    pub fn broken(&self) -> (ExprKind, Type) {
        (ExprKind::Broken, Type::Broken)
    }

    /// A value that is wrong, with its place.
    pub fn broken_at(&self, span: Span) -> Expr {
        Expr { kind: ExprKind::Broken, ty: Type::Broken, span }
    }
}

/// The value as `wanted`, where an int stands for a float.
pub fn fitted(value: Expr, wanted: &Type) -> Expr {
    if *wanted != Type::Float || value.ty != Type::Int {
        return value;
    }

    let span = value.span;
    Expr { kind: ExprKind::ToFloat(Box::new(value)), ty: Type::Float, span }
}
