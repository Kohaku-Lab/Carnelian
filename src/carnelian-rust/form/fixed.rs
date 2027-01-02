//! Values that are known before the program runs, as they stand in a Rust `const`.

use crate::form::rust::Expr;
use crate::layout;
use crate::program::{self, ExprKind, Program};
use crate::types::{Limit, Type};

/// A limit is a constant of the operand's storage type, even outside the range of i64.
pub(super) fn limit(ty: &Type, end: Limit) -> Expr {
    let name = match end {
        Limit::Min => "MIN",
        Limit::Max => "MAX",
    };
    Expr::Name(format!("{}::{name}", layout::stored(ty)))
}

/// The Rust of a value for which `is_static_value` holds. Texts and bytes are borrowed for good.
pub fn fixed(program: &Program, value: &program::Expr) -> Option<Expr> {
    let all = |values: &[program::Expr]| {
        values.iter().map(|one| fixed(program, one)).collect::<Option<Vec<_>>>()
    };

    Some(match &value.kind {
        ExprKind::Int(number) => Expr::Int(*number),
        ExprKind::Limit(end) => limit(&value.ty, *end),
        ExprKind::Float(number) => Expr::Float(*number),
        ExprKind::Bool(is_so) => Expr::Bool(*is_so),
        ExprKind::Text(text) => Expr::Text(text.clone()),
        ExprKind::Bytes(bytes) => Expr::Bytes(bytes.clone()),
        ExprKind::Nothing if value.ty == Type::None => Expr::Unit,
        ExprKind::Nothing => Expr::name("None"),

        ExprKind::Const(one) => Expr::Name(layout::const_name(&one.name)),
        ExprKind::ClassConst { of, name, .. } => {
            Expr::Name(format!("{}::{}", layout::owner_name(program, of), layout::const_name(name)))
        }
        ExprKind::Narrowed(inner) => fixed(program, inner)?,
        ExprKind::Some(inner) => Expr::call("Some", fixed(program, inner)?),
        ExprKind::Distinct(inner) => {
            Expr::call(&layout::type_name(value.ty.key()?), fixed(program, inner)?)
        }

        ExprKind::Tuple(parts) => Expr::Tuple(all(parts)?),
        ExprKind::Variant { of, name, args } => variant(program, of, name, all(args)?),
        _ => return None,
    })
}

/// What gives a constant of a class that has to be made first, for another one that is the same.
pub fn passed_on(program: &Program, value: &program::Expr) -> Option<Expr> {
    let ExprKind::ClassConst { of, name, lazy: true, .. } = &value.kind else { return None };
    let function = format!("{}::{}", layout::owner_name(program, of), layout::const_name(name));
    Some(Expr::Call { function, args: Vec::new() })
}

/// One of an enum, with its parts by their names or their places.
pub fn variant(program: &Program, of: &str, which: &str, parts: Vec<Expr>) -> Expr {
    let head = format!("{}::{}", layout::type_name(of), layout::variant_name(which));
    let variant = program.variants(of).iter().find(|one| one.name == which);

    let fields = variant.map_or(&[][..], |one| &one.parts);
    if fields.is_empty() {
        return Expr::Name(head);
    }

    // An enum in itself has no size without a box.
    let parts = fields.iter().zip(parts).map(|(field, part)| match layout::boxed(of, &field.ty) {
        true => (field, Expr::call("Box::new", part)),
        false => (field, part),
    });
    if fields[0].name == "0" {
        let args = parts.map(|(_, part)| part).collect();
        return Expr::Call { function: head, args };
    }
    let fields = parts.map(|(field, part)| (layout::name(&field.name), part)).collect();
    Expr::Record { name: head, fields }
}
