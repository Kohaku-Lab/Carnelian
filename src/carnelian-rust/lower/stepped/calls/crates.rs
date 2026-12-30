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
            let local = Box::new(self.local(*slot));
            let kind = match &value.kind {
                ExprKind::Lend(_) => ExprKind::Lend(local),
                ExprKind::Give(_) => ExprKind::Give(local),
                // Rust wants the character itself.
                ExprKind::Text(_) if matches!(shape, Some(Shape::Char)) => value.kind.clone(),
                _ => return *local,
            };

            program::Expr { kind, ..value.clone() }
        });
        let of = call.of.as_ref().and_then(|_| given.next());
        let args: Vec<program::Expr> = given.collect();

        // A crate that takes something for good needs more than a pointer to it.
        let takes_shared =
            |one: &&program::Expr| matches!(one.kind, ExprKind::Give(_)) && is_shared(&one.ty);
        if args.iter().chain(&of).any(|one| takes_shared(&one)) {
            return None;
        }

        let lent = args.iter().chain(&of).filter(|one| matches!(one.kind, ExprKind::Lend(_)));
        let lent = lent.filter_map(|one| one.children()[0].root());
        self.low.plan.changing.extend(lent);
        let call = RustCall { of, args, ..call.clone() };
        let (made, rep) = self.low.rust_call(&call, self.span);
        self.low.plan.changing.clear();

        // What may fail is still what Rust gives, also where that is an int or a text of its own.
        let (gives, span) = (call.gives.clone(), self.span);
        let is_new = is_shared(ty);
        if call.raises {
            let marker = Expr::name("value");
            let (inner, rep) = self.low.given(marker, &gives, span);
            let kept = Lowered::new(inner, rep).owned(ty);
            let kept = if is_new { shared(kept) } else { kept };
            return Some((made, Box::new(move |value| replaced(kept, value))));
        }

        let made = Lowered::new(made, rep).owned(ty);
        Some((made, if is_new { Box::new(shared) } else { Box::new(|value| value) }))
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
