//! `xs.sort(key=..., reverse=...)`.

use crate::lower::declarations::{Local, Lowerer};
use crate::lower::forms::{Expr, Helper};
use crate::lower::values::{Lowered, Rep};
use crate::program::{ExprKind, Key, Sort};
use crate::source::Span;
use crate::types::Type;

impl Lowerer<'_> {
    /// `list.sort_by(|a, b| ...)`. Items that are equal stay in their order.
    pub fn sort(&mut self, sort: &Sort, span: Span) -> Expr {
        let list = self.locals[&sort.list].clone();
        let (a, b) = (self.plan.free("a"), self.plan.free("b"));

        // What is compared, for either item.
        let left = self.compared(sort, &a);
        let right = self.compared(sort, &b);
        let ty = sort.key.as_ref().map_or(&sort.item, |key| &key.value.ty);

        let upward = self.compare(&left, &right, ty, span);
        let value = match sort.reverse.as_ref().map(|reverse| (reverse, &reverse.kind)) {
            None | Some((_, ExprKind::Bool(false))) => upward,
            Some((_, ExprKind::Bool(true))) => self.compare(&right, &left, ty, span),
            Some((reverse, _)) => Expr::Choose {
                condition: Box::new(self.plain(reverse)),
                yes: Box::new(self.compare(&right, &left, ty, span)),
                no: Box::new(upward),
            },
        };

        let is_copied = sort.item.is_plain() || list.is_view;
        let params = [a, b].map(|name| item(sort, name, is_copied)).to_vec();
        let closure = Expr::Closure { params, value: Box::new(value) };
        Expr::Name(list.name).method("sort_by", vec![closure])
    }

    /// What is compared for the item called `rust`.
    fn compared(&mut self, sort: &Sort, rust: &str) -> Lowered {
        let rep = if sort.item.is_plain() { Rep::Plain } else { Rep::Ref };
        let Some(Key { name, value }) = &sort.key else {
            return Lowered::new(Expr::Name(rust.to_owned()), rep);
        };

        let local = Local { name: rust.to_owned(), rep, is_view: false };
        self.with_local(name, local, |lowerer| lowerer.value(value))
    }

    /// The order of two values of type `ty`.
    fn compare(&mut self, left: &Lowered, right: &Lowered, ty: &Type, span: Span) -> Expr {
        let (left, right) = (left.clone(), right.clone());

        if *ty == Type::Float {
            let line = self.line(span);
            return self.help(Helper::Order, vec![left.expr, right.expr, line]);
        }

        let right = match right.rep {
            Rep::Plain => right.expr.borrow(),
            _ => right.read(),
        };
        left.expr.method("cmp", vec![right])
    }
}

/// The pattern for an item called `name`.
fn item(sort: &Sort, name: String, is_copied: bool) -> String {
    let is_used = match &sort.key {
        Some(key) => key.value.names().contains(key.name.as_str()),
        None => true,
    };

    match (is_used, is_copied) {
        (false, _) => "_".to_owned(),
        (true, true) => format!("&{name}"),
        (true, false) => name,
    }
}
