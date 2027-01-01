//! What a stored callback can remember after the function that made it has returned.

use std::collections::BTreeSet;

use crate::check::checker::Checker;
use crate::types::Type;

/// A shared object can change without replacing the name that a callback captured.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Capture {
    Value,
    Shared,
}

impl Checker {
    /// A composite retains each component as it would be retained by itself.
    pub(super) fn capture_kind(&self, ty: &Type) -> Option<Capture> {
        self.contents(ty, &mut BTreeSet::new())
    }

    /// Inspect each named value once. A recursive edge adds no new field to check.
    fn contents(&self, ty: &Type, seen: &mut BTreeSet<String>) -> Option<Capture> {
        let fields = match ty {
            Type::Int
            | Type::BigInt
            | Type::Float
            | Type::Bool
            | Type::Sized(_)
            | Type::None
            | Type::Str
            | Type::Bytes
            | Type::Function(_) => return Some(Capture::Value),

            Type::List(_) | Type::Set(_) | Type::Dict(..) => return Some(Capture::Shared),
            Type::Class(name, _) if !name.is_error => return Some(Capture::Shared),
            Type::Maybe(inner) | Type::Distinct(_, inner) => return self.contents(inner, seen),
            Type::Tuple(parts) => parts.iter().collect::<Vec<_>>(),

            Type::Class(name, _) => {
                if !seen.insert(name.path.clone()) {
                    return Some(Capture::Value);
                }
                self.heads.get(&name.path)?.params.iter().map(|p| &p.ty).collect()
            }

            Type::Enum(one) => {
                if !seen.insert(one.name.clone()) {
                    return Some(Capture::Value);
                }
                let variants = self.variants.get(&one.name)?;
                variants.iter().flat_map(|(_, head)| &head.params).map(|p| &p.ty).collect()
            }
            _ => return None,
        };

        let mut kind = Capture::Value;
        for field in fields {
            if self.contents(field, seen)? == Capture::Shared {
                kind = Capture::Shared;
            }
        }
        Some(kind)
    }
}
