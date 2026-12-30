//! Calls of crates.

use crate::imports::Shape;
use crate::lower::forms::Expr;
use crate::lower::stepped::calls::Keeps;
use crate::lower::stepped::{is_shared, shared, Stepped};
use crate::lower::values::Lowered;
use crate::program::{self, ExprKind, FileCall, RustCall, RustName};
use crate::steps::Slot;
use crate::types::Type;

impl Stepped<'_, '_> {
    /// A call of a crate, with a slot for each of its values.
    pub fn of_crate(&mut self, call: &RustCall, args: &[Slot], ty: &Type) -> Option<(Expr, Keeps)> {
        let shapes = call.of.iter().map(|_| None).chain(call.takes.iter().map(Some));
        let values = call.values().into_iter().zip(args).zip(shapes);

        let mut given = values.map(|((value, slot), shape)| {
            let literal = match &value.kind {
                ExprKind::Give(inner) => inner,
                _ => value,
            };
            if (matches!(shape, Some(Shape::Char))
                || matches!(shape, Some(Shape::Text)) && matches!(value.kind, ExprKind::Give(_)))
                && matches!(literal.kind, ExprKind::Text(_))
            {
                return literal.clone();
            }

            let local = Box::new(self.local(*slot));
            let kind = match &value.kind {
                ExprKind::Lend(_) => ExprKind::Lend(local),
                ExprKind::Give(_) | ExprKind::Own(_) => ExprKind::Give(local),
                _ => return *local,
            };

            program::Expr { kind, ..value.clone() }
        });
        let of = call.of.as_ref().and_then(|_| given.next());
        let args: Vec<program::Expr> = given.collect();

        let lent = args.iter().chain(&of).filter(|one| matches!(one.kind, ExprKind::Lend(_)));
        let lent = lent.filter_map(|one| one.children()[0].root());
        self.low.plan.changing.extend(lent);
        let call = RustCall { of, args, ..call.clone() };
        let (made, rep) = self.low.rust_call(&call, self.span);
        self.low.plan.changing.clear();

        // What may fail is still what Rust gives, also where that is an int or a text of its own.
        if call.raises {
            return Some((made, self.received(&call.gives, ty)));
        }
        if call.lends_items() {
            return Some((made, Box::new(|one| one)));
        }
        let made = Lowered::new(made, rep).owned(ty);
        let ty = ty.clone();
        Some((made, Box::new(move |value| Self::from_rust(&ty, value))))
    }

    /// A Rust value on the success path of a call or an iterator.
    pub fn received(&mut self, shape: &Shape, ty: &Type) -> Keeps {
        let (inner, rep) = self.low.given(Expr::name("value"), shape, self.span);
        let kept = Self::from_rust(ty, Lowered::new(inner, rep).owned(ty));
        Box::new(move |value| replaced(kept, value))
    }

    /// Objects supplied as concrete data by a crate, including collection elements.
    pub fn from_rust(ty: &Type, made: Expr) -> Expr {
        let each = |item| {
            let value = Box::new(Self::from_rust(item, Expr::name("one")));
            Expr::Closure { params: vec!["one".to_owned()], value }
        };

        match ty {
            Type::Maybe(item) if is_shared(item) => made.method("map", vec![each(item)]),
            Type::List(item) if is_shared(item) => {
                let items = made.method("into_iter", vec![]).method("map", vec![each(item)]);
                shared(items.method("collect::<Vec<_>>", vec![]))
            }
            ty if is_shared(ty) => shared(made),
            _ => made,
        }
    }
}

/// Whether a call does this with a file.
pub fn is_file(call: &RustCall, what: FileCall) -> bool {
    matches!(call.name, RustName::OfFile(one) if one == what)
}

/// `value` where the name `value` stands in an expression.
fn replaced(inside: Expr, value: Expr) -> Expr {
    match inside {
        Expr::Name(name) if name == "value" => value,
        Expr::Method { on, name, args } => {
            Expr::Method { on: Box::new(replaced(*on, value)), name, args }
        }
        Expr::Deref(of) => Expr::Deref(Box::new(replaced(*of, value))),
        Expr::Cast { value: of, ty } => Expr::Cast { value: Box::new(replaced(*of, value)), ty },

        Expr::Call { function, mut args } if !args.is_empty() => {
            let first = replaced(args.remove(0), value);
            args.insert(0, first);
            Expr::Call { function, args }
        }

        Expr::Help { helper, mut args } if !args.is_empty() => {
            let first = replaced(args.remove(0), value);
            args.insert(0, first);
            Expr::Help { helper, args }
        }
        other => other,
    }
}
