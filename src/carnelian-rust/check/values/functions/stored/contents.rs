//! What a stored callback can remember after the function that made it has returned.

use std::collections::BTreeSet;

use crate::check::checker::Checker;
use crate::program::{Closure, ExprKind, Stmt, VarId};
use crate::types::Type;

impl Checker {
    /// A composite retains each component as it would be retained by itself.
    pub(super) fn can_capture(&self, ty: &Type) -> bool {
        self.contents(ty, &mut BTreeSet::new()).is_some()
    }

    /// Inspect each named value once. A recursive edge adds no new field to check.
    fn contents(&self, ty: &Type, seen: &mut BTreeSet<String>) -> Option<()> {
        let fields = match ty {
            Type::Int
            | Type::BigInt
            | Type::Float
            | Type::Bool
            | Type::Sized(_)
            | Type::None
            | Type::Str
            | Type::Bytes
            | Type::Function(_) => return Some(()),

            Type::List(_) | Type::Set(_) | Type::Dict(..) => return Some(()),
            Type::Class(name, _) if !name.is_error => return Some(()),
            Type::Maybe(inner) | Type::Distinct(_, inner) => return self.contents(inner, seen),
            Type::Tuple(parts) => parts.iter().collect::<Vec<_>>(),

            Type::Class(name, _) => {
                if !seen.insert(name.path.clone()) {
                    return Some(());
                }
                self.heads.get(&name.path)?.params.iter().map(|p| &p.ty).collect()
            }

            Type::Enum(one) => {
                if !seen.insert(one.name.clone()) {
                    return Some(());
                }
                let variants = self.variants.get(&one.name)?;
                variants.iter().flat_map(|(_, head)| &head.params).map(|p| &p.ty).collect()
            }
            _ => return None,
        };

        for field in fields {
            self.contents(field, seen)?;
        }
        Some(())
    }

    /// Offers a factory with the actual signature and the independent value it needs.
    pub(super) fn factory(&self, closure: &Closure, var: VarId) -> String {
        let args = closure.params.iter().map(|var| self.vars[*var].ty.to_string());
        let args = args.collect::<Vec<_>>().join(", ");
        let result = match &closure.gives {
            Type::None => String::new(),
            ty => format!(" -> {ty}"),
        };

        let parameter =
            needed_part(closure, var).unwrap_or_else(|| format!("value: {}", closure.gives));
        format!("def make({parameter}) -> ({args}){result}:")
    }
}

/// The non-changing field or item that the callback needs from an object.
fn needed_part(closure: &Closure, var: VarId) -> Option<String> {
    let mut part = None;
    let values = closure.body.iter().flat_map(Stmt::values).chain(closure.value.iter());

    for expr in values {
        expr.walk(&mut |one| {
            if one.root() == Some(var) && !one.ty.can_change() {
                match &one.kind {
                    ExprKind::Field { name, .. } => part = Some(format!("{name}: {}", one.ty)),
                    ExprKind::Index { .. } => part = Some(format!("item: {}", one.ty)),

                    _ => {}
                }
            }
        });
    }
    part
}
