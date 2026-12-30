//! Values where another type is wanted that they fit into.

use crate::check::values::calls::written_in;
use crate::program::{Expr, ExprKind};
use crate::types::builtins::Function;
use crate::types::Type;

/// The value as `wanted`, where an int stands for a float, and any value for one that may be `None`.
pub fn fitted(value: Expr, wanted: &Type) -> Expr {
    if let Type::Own(inner) = wanted {
        return owning(fitted(value, inner));
    }
    if let Some(union) = wanted.union() {
        if union.members.contains(&value.ty) {
            let (span, name) = (value.span, value.ty.tag());
            let kind = ExprKind::Variant { of: union.name.clone(), name, args: vec![value] };
            return Expr { kind, ty: wanted.clone(), span };
        }
        return value;
    }

    if let Type::Maybe(inner) = wanted {
        if matches!(value.kind, ExprKind::Nothing) {
            return Expr { ty: wanted.clone(), ..value };
        }

        let value = match value.ty {
            Type::Maybe(_) | Type::None | Type::Broken => return value,
            _ => fitted(value, inner),
        };
        if !inner.takes(&value.ty) {
            return value;
        }

        let span = value.span;
        return Expr { kind: ExprKind::Some(Box::new(value)), ty: wanted.clone(), span };
    }

    if let Type::Sized(size) = wanted {
        return written_in(value, *size);
    }
    if *wanted == Type::BigInt && value.ty == Type::Int {
        let span = value.span;
        let kind = ExprKind::Builtin { function: Function::BigInt, args: vec![value] };
        return Expr { kind, ty: Type::BigInt, span };
    }
    if *wanted != Type::Float || !matches!(value.ty, Type::Int | Type::BigInt) {
        return value;
    }

    let span = value.span;
    Expr { kind: ExprKind::ToFloat(Box::new(value)), ty: Type::Float, span }
}

/// The value where it is not `None`.
pub fn known(value: Expr) -> Expr {
    let Type::Maybe(inner) = &value.ty else { return value };

    let (ty, span) = ((**inner).clone(), value.span);
    Expr { kind: ExprKind::Known(Box::new(value)), ty, span }
}

/// A value that goes right into a list or a dict, without a pointer to it.
pub fn owning(value: Expr) -> Expr {
    let (ty, span) = (Type::Own(Box::new(value.ty.clone())), value.span);
    match value.ty {
        Type::Broken => value,
        _ => Expr { kind: ExprKind::Own(Box::new(value)), ty, span },
    }
}
