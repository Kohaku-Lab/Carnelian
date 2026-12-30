//! Values that are known before the program runs, as they stand in a Rust `const`.

use crate::form::rust::Expr;
use crate::layout;
use crate::program::{self, ExprKind};
use crate::types::Type;

/// The Rust of a value for which `is_static_value` holds. Texts and bytes are borrowed for good.
pub fn fixed(value: &program::Expr) -> Option<Expr> {
    let all = |values: &[program::Expr]| values.iter().map(fixed).collect::<Option<Vec<_>>>();

    Some(match &value.kind {
        ExprKind::Int(number) => Expr::Int(*number),
        ExprKind::Float(number) => Expr::Float(*number),
        ExprKind::Bool(is_so) => Expr::Bool(*is_so),
        ExprKind::Text(text) => Expr::Text(text.clone()),
        ExprKind::Bytes(bytes) => Expr::Bytes(bytes.clone()),
        ExprKind::Nothing if value.ty == Type::None => Expr::Unit,
        ExprKind::Nothing => Expr::name("None"),

        ExprKind::Const(one) => Expr::Name(layout::const_name(&one.name)),
        ExprKind::ClassConst { of, name, .. } => {
            Expr::Name(format!("{}::{}", layout::type_name(of), layout::const_name(name)))
        }
        ExprKind::Narrowed(inner) => fixed(inner)?,
        ExprKind::Some(inner) => Expr::call("Some", fixed(inner)?),
        ExprKind::Distinct(inner) => Expr::call(&layout::type_name(value.ty.key()?), fixed(inner)?),

        ExprKind::Tuple(parts) => Expr::Tuple(all(parts)?),
        ExprKind::Variant { of, name, args } => {
            let head = format!("{}::{}", layout::type_name(of), layout::variant_name(name));
            if args.is_empty() {
                Expr::Name(head)
            } else {
                Expr::Call { function: head, args: all(args)? }
            }
        }
        _ => return None,
    })
}
