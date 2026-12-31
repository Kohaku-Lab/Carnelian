//! What may be found again on a way through all that is in it.

use std::collections::BTreeSet;

use crate::check::checker::Checker;
use crate::types::builtins::Function;
use crate::types::Type;

impl Checker {
    /// The function itself, or for a `clone` the one that expects a way back.
    pub fn copier(&self, function: Function, of: &Type) -> Function {
        match function {
            Function::Clone if self.leads_back(of) => Function::CloneRound,
            _ => function,
        }
    }

    /// Whether something of this type may be in itself, however far inside.
    fn leads_back(&self, ty: &Type) -> bool {
        let mut open = match ty {
            Type::List(item) | Type::Set(item) => vec![(**item).clone()],
            Type::Dict(key, value) => vec![(**key).clone(), (**value).clone()],
            Type::Class(name, _) => self.held_by(name),
            _ => return false,
        };

        let mut seen = BTreeSet::new();
        while let Some(one) = open.pop() {
            // Any class below may be behind it.
            if one.has(&|part| matches!(part, Type::Any(..)) || is_same(part, ty)) {
                return true;
            }

            let names = self.classes.iter().chain(self.variants.keys());
            for name in names.filter(|name| one.has(&|part| part.key() == Some(name))) {
                if seen.insert(name.clone()) {
                    open.extend(self.held_by(name));
                }
            }
        }
        false
    }

    /// The types of the fields of a class, or of the parts of an enum.
    fn held_by(&self, name: &str) -> Vec<Type> {
        let class = self.heads.get(name).into_iter();
        let variants = self.variants.get(name).into_iter().flatten().map(|(_, head)| head);
        class.chain(variants).flat_map(|head| &head.params).map(|one| one.ty.clone()).collect()
    }
}

/// Whether two types are the same, or may be once their open parts are chosen.
fn is_same(one: &Type, other: &Type) -> bool {
    let is_open = one.has(&|part| matches!(part, Type::Param(_)));
    match (one, other) {
        (Type::Class(one, _), Type::Class(other, _)) => one.path == other.path,
        (Type::List(_), Type::List(_)) | (Type::Set(_), Type::Set(_)) if is_open => true,
        (Type::Dict(..), Type::Dict(..)) if is_open => true,
        _ => one == other,
    }
}
