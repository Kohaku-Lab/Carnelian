//! An item, or a stretch of items.

use crate::check::checker::Checker;
use crate::program::{Expr, ExprKind};
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::Type;

impl Checker {
    /// `of[at]`.
    pub fn index(&mut self, of: &tree::Expr, at: &tree::Expr) -> (ExprKind, Type) {
        let whole = of.span.to(at.span);
        let of = self.value(of);
        if let Some(one) = self.special_item(&of, at, whole) {
            return (one.kind, one.ty);
        }
        if let Type::Dict(..) = of.ty {
            return self.at_key(of, at);
        }

        if of.ty == Type::Str {
            let message = "a character has no number in a str".to_owned();
            self.wrong_type(
                of.span,
                message,
                "make a list of them first",
                "text.chars()".to_owned(),
            );
            return self.broken();
        }

        if let Type::Tuple(parts) = of.ty.clone() {
            return self.part_at(of, &parts, at);
        }
        if of.ty == Type::Bytes {
            let at = self.place(at);
            return (ExprKind::Index { of: Box::new(of), at: Box::new(at) }, Type::Int);
        }
        let item = self.need_list(&of, "an item is taken from");
        let at = self.place(at);

        (ExprKind::Index { of: Box::new(of), at: Box::new(at) }, item)
    }

    /// `of[from:to]`.
    pub fn slice(
        &mut self,
        of: &tree::Expr,
        from: &Option<Box<tree::Expr>>,
        to: &Option<Box<tree::Expr>>,
    ) -> (ExprKind, Type) {
        let written = write_value(of);
        let of = self.value(of);
        if of.ty == Type::Str {
            let message = "a slice is taken from a list, and this is str".to_owned();
            let write = format!("list({written})[...]");
            self.wrong_type(of.span, message, "take it from the characters", write);
            return self.broken();
        }
        let ty = match of.ty {
            Type::Bytes => Type::Bytes,
            _ => Type::List(Box::new(self.need_list(&of, "a slice is taken from"))),
        };

        let from = from.as_ref().map(|one| Box::new(self.place(one)));
        let to = to.as_ref().map(|one| Box::new(self.place(one)));

        (ExprKind::Slice { of: Box::new(of), from, to }, ty)
    }

    /// The number of a place in a list.
    pub fn place(&mut self, at: &tree::Expr) -> Expr {
        self.expected(at, &Type::Int, |given| {
            format!("a place in a list is int, and this is {given}")
        })
    }
}
