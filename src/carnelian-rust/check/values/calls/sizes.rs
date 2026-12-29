//! Numbers that have only so much room.

use crate::check::checker::Checker;
use crate::check::values::calls::arguments::many;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::syntax::tree;
use crate::types::{Size, Type};

impl Checker {
    /// `size(value)`, which stops the program when the value does not fit.
    pub fn of_size(
        &mut self,
        size: Size,
        args: &[tree::Arg],
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        let name = size.name();
        let [tree::Arg { name: None, value }] = args else {
            let message = format!("`{name}` takes 1 value, and gets {}", many(args.len()));
            self.wrong_type(call.span, message, "what it takes", format!("{name}(x)"));
            return self.not_called(args);
        };

        let value = self.value(value);
        let fits = value.ty == Type::Int || size.is_float() && value.ty == Type::Float;
        if !fits && value.ty != Type::Broken {
            let takes = if size.is_float() { "an int or a float" } else { "an int" };
            let message = format!("`{name}` takes {takes}, and this is {}", value.ty);
            self.wrong(Kind::Type, value.span, message);
            return (ExprKind::Broken, Type::Sized(size));
        }

        self.has_room(&value, size);
        (ExprKind::Narrowed(Box::new(value)), Type::Sized(size))
    }

    /// Checks that a number that is written out fits. Gives whether it does.
    pub fn has_room(&mut self, value: &Expr, size: Size) -> bool {
        let number = match value.kind {
            ExprKind::Int(number) if !size.holds(number) => number.to_string(),
            ExprKind::Float(number) if size.is_float() && !size.holds_float(number) => {
                format!("{number:?}")
            }
            _ => return true,
        };
        let message = format!("{number} does not fit into {}", size.name());
        self.wrong(Kind::Type, value.span, message);
        false
    }
}

/// A number that is known, as a value of this size keeps it. Nothing, if it does not fit.
pub fn kept_in(number: &ExprKind, size: Size) -> Option<ExprKind> {
    let of_float = |number: f64| {
        let kept = ExprKind::Float(f64::from(number as f32));
        size.holds_float(number).then_some(kept)
    };
    match number {
        ExprKind::Int(number) if size.is_float() => of_float(*number as f64),
        ExprKind::Int(number) => size.holds(*number).then_some(ExprKind::Int(*number)),
        ExprKind::Float(number) => of_float(*number),
        _ => None,
    }
}

/// The value as an int or a float, if it is a number that has only so much room.
pub fn widened(value: Expr) -> Expr {
    let ty = value.ty.widened().clone();
    if ty == value.ty {
        return value;
    }

    let span = value.span;
    Expr { kind: ExprKind::Widened(Box::new(value)), ty, span }
}

/// The same place, without having been read as an int or a float.
pub fn as_it_is(value: Expr) -> Expr {
    match value.kind {
        ExprKind::Widened(inner) => *inner,
        _ => value,
    }
}

/// The value where there is only so much room, if it is a number that is written out and fits.
pub fn written_in(value: Expr, size: Size) -> Expr {
    let fits = match value.kind {
        ExprKind::Int(number) => size.holds(number),
        ExprKind::Float(number) => size.holds_float(number),
        _ => false,
    };
    if !fits {
        return value;
    }

    let span = value.span;
    Expr { kind: ExprKind::Narrowed(Box::new(value)), ty: Type::Sized(size), span }
}
