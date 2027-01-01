//! Numbers that have only so much room.

use crate::check::checker::Checker;
use crate::check::values::calls::counts::many;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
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
        if self.has_keyword(name, args) {
            return self.not_called(args);
        }
        let [tree::Arg { value, .. }] = args else {
            let message = format!("`{name}` takes 1 value, and gets {}", many(args.len()));
            self.wrong_type(call.span, message, "what it takes", format!("{name}(x)"));
            return self.not_called(args);
        };

        let value = as_it_is(self.value_as(value, Some(&Type::Sized(size))));
        if value.ty == Type::Sized(size) {
            return (value.kind, value.ty);
        }

        let value = if value.ty == Type::BigInt {
            use crate::types::builtins::Function;
            let target = if size.is_float() {
                (Function::Float, Type::Float)
            } else {
                (Function::Int, Type::Int)
            };
            crate::check::values::operators::converted(value, target.0, target.1)
        } else {
            widened(value)
        };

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

    /// A scalar in a wrapper with an identity of its own.
    pub fn distinct_value(
        &mut self,
        name: String,
        base: Type,
        args: &[tree::Arg],
        call: &tree::Expr,
        has_types: bool,
    ) -> (ExprKind, Type) {
        if has_types {
            let message = format!("`{name}` needs no type in brackets");
            self.wrong_type(call.span, message, "call it directly", format!("{name}(...)"));
        }
        if self.has_keyword(&name, args) {
            return self.not_called(args);
        }

        let [tree::Arg { value, .. }] = args else {
            let message = format!("`{name}` takes one {base}");
            self.wrong_type(call.span, message, "what it takes", format!("{name}(x)"));
            return self.not_called(args);
        };

        let value = match base {
            Type::Sized(size) => {
                let arg = as_it_is(self.value(value));
                if arg.ty == base {
                    arg
                } else {
                    let arg = widened(arg);

                    if !(arg.ty == Type::Int
                        || size.is_float() && arg.ty == Type::Float
                        || arg.ty == Type::Broken)
                    {
                        self.differs(&arg, &base, |ty| {
                            format!("`{name}` needs a {base}, not {ty}")
                        });
                        return self.broken();
                    }

                    self.has_room(&arg, size);
                    Expr {
                        span: arg.span,
                        kind: ExprKind::Narrowed(Box::new(arg)),
                        ty: base.clone(),
                    }
                }
            }
            _ => self.expected(value, &base, |ty| format!("`{name}` needs a {base}, not {ty}")),
        };

        (ExprKind::Distinct(Box::new(value)), Type::Distinct(name, Box::new(base)))
    }

    /// Takes the number inside a distinct value, with the usual widening on read.
    pub fn scalar_inside(&mut self, arg: &Expr, wanted: Type, span: Span) -> (ExprKind, Type) {
        let Type::Distinct(_, base) = &arg.ty else { return self.broken() };
        if base.widened() != &wanted {
            let message = format!("{} holds a {base}", arg.ty);
            self.wrong_type(
                arg.span,
                message,
                "take its value",
                format!("{}(...)", base.widened()),
            );
            return self.broken();
        }

        let kind = ExprKind::Part { of: Box::new(arg.clone()), at: 0 };
        let one = widened(Expr { kind, ty: *base.clone(), span });
        (one.kind, one.ty)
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
        let stored = if size == Size::F32 { f64::from(number as f32) } else { number };
        let kept = ExprKind::Float(stored);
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

/// Convert directly from the stored width without losing an unsigned high bit.
pub(super) fn range_integer(value: Expr) -> Expr {
    if value.ty == Type::BigInt {
        return value;
    }
    let span = value.span;
    let kind =
        ExprKind::Builtin { function: crate::types::builtins::Function::BigInt, args: vec![value] };
    Expr { kind, ty: Type::BigInt, span }
}

/// Display retains the stored integer, even when it exceeds a signed word.
pub fn stored_numbers(value: Expr) -> Expr {
    if value.ty == Type::Int {
        as_it_is(value)
    } else {
        value
    }
}

/// A width that would lose its high bit on the way to storage.
pub fn unsigned_word(value: &Expr) -> Option<Size> {
    let original = match &value.kind {
        ExprKind::Widened(inner) => inner.as_ref(),
        _ => value,
    };
    match original.ty {
        Type::Sized(size @ (Size::U64 | Size::Usize)) => Some(size),
        _ => None,
    }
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

    crate::check::values::operators::at_width(value, size)
}
