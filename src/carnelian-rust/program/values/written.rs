//! Values that are written out: the same ones with other names and types.

use crate::program::{Expr, ExprKind};
use crate::types::Type;

impl Expr {
    /// The same value of a default or of the whole file, where `name` changes each name of a type or a
    /// value, and `ty` each type.
    pub fn rewritten(&self, name: &dyn Fn(&str) -> String, ty: &dyn Fn(&Type) -> Type) -> Expr {
        let one = |value: &Expr| Box::new(value.rewritten(name, ty));
        let all = |values: &[Expr]| values.iter().map(|value| *one(value)).collect();

        let kind = match &self.kind {
            ExprKind::Const(of) => {
                ExprKind::Const(crate::program::ConstRef { name: name(&of.name), lazy: of.lazy })
            }

            ExprKind::Call { function, types, is_told, .. } => ExprKind::Call {
                function: name(function),
                returned: Vec::new(),
                types: types.iter().map(ty).collect(),
                is_told: *is_told,
                is_async: false,
                args: Vec::new(),
                lent: None,
                gives_own: None,
            },

            ExprKind::ClassConst { of, name: which, lazy, by: _ } => {
                ExprKind::ClassConst { of: name(of), name: which.clone(), lazy: *lazy, by: None }
            }
            ExprKind::Variant { of, name: which, args } => {
                let of = if self.ty.union().is_some() { of.clone() } else { name(of) };
                ExprKind::Variant { of, name: which.clone(), args: all(args) }
            }

            ExprKind::Make { class, left_out, args } => {
                ExprKind::Make { class: name(class), left_out: left_out.clone(), args: all(args) }
            }
            ExprKind::List(items) => ExprKind::List(all(items)),
            ExprKind::Fixed(items) => ExprKind::Fixed(all(items)),
            ExprKind::Set(items) => ExprKind::Set(all(items)),
            ExprKind::Tuple(parts) => ExprKind::Tuple(all(parts)),
            ExprKind::Dict(entries) => {
                let entries = entries.iter();
                ExprKind::Dict(entries.map(|(key, value)| (*one(key), *one(value))).collect())
            }

            ExprKind::Some(inner) => ExprKind::Some(one(inner)),
            ExprKind::ToFloat(inner) => ExprKind::ToFloat(one(inner)),
            ExprKind::Narrowed(inner) => ExprKind::Narrowed(one(inner)),
            ExprKind::Negate(inner) => ExprKind::Negate(one(inner)),
            kind => kind.clone(),
        };
        Expr { kind, ty: ty(&self.ty), span: self.span }
    }
}
