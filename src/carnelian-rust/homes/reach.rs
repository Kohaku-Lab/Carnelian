//! Which types a value of a type can hold.

use std::collections::HashMap;

use crate::program::Program;
use crate::types::Type;

/// The types of the fields and parts of what a program declares.
pub struct Reach {
    parts: HashMap<String, Vec<Type>>,
}

impl Reach {
    /// Looks at every class and enum that the program knows.
    pub fn new(program: &Program) -> Self {
        let classes = program.classes.iter().chain(&program.others);
        let classes = classes.map(|one| {
            (one.name.path.clone(), one.fields.iter().map(|field| field.ty.clone()).collect())
        });

        let enums = program.enums.iter().chain(&program.other_enums).map(|one| {
            let parts = one.variants.iter().flat_map(|variant| &variant.parts);
            (one.name.clone(), parts.map(|part| part.ty.clone()).collect())
        });
        Self { parts: classes.chain(enums).collect() }
    }

    /// Whether something of the type `wanted` can be a value of the type `from`, or be in one.
    pub fn holds(&self, from: &Type, wanted: &Type) -> bool {
        let wanted = wanted.bare();
        let mut open = vec![from.clone()];
        let mut seen: Vec<Type> = Vec::new();

        while let Some(ty) = open.pop() {
            let ty = ty.bare().clone();
            if seen.contains(&ty) {
                continue;
            }

            // What is any of several may be one that nobody sees here.
            let is_kind = |one: &Type, other: &Type| {
                matches!(one, Type::Any(..)) && matches!(other, Type::Any(..) | Type::Class(..))
            };
            if ty == *wanted || is_kind(&ty, wanted) || is_kind(wanted, &ty) {
                return true;
            }
            open.extend(self.inside(&ty));
            seen.push(ty);
        }
        false
    }

    /// Whether something that can change may be in values of both types.
    pub fn meet(&self, one: &Type, other: &Type) -> bool {
        self.within(one).iter().any(|ty| ty.can_change() && self.holds(other, ty))
    }

    /// Every type of a value that may be in one of the type `from`, and that type itself.
    fn within(&self, from: &Type) -> Vec<Type> {
        let mut open = vec![from.clone()];
        let mut seen: Vec<Type> = Vec::new();

        while let Some(ty) = open.pop() {
            let ty = ty.bare().clone();
            if !seen.contains(&ty) {
                open.extend(self.inside(&ty));
                seen.push(ty);
            }
        }
        seen
    }

    /// The types of what is one step inside of a value.
    pub fn inside(&self, ty: &Type) -> Vec<Type> {
        match ty {
            Type::List(item) | Type::Set(item) => vec![(**item).clone()],
            Type::Maybe(inner) => vec![(**inner).clone()],
            Type::Dict(key, value) => vec![(**key).clone(), (**value).clone()],
            Type::Tuple(parts) => parts.clone(),
            Type::Rust(one) => one.stored.iter().map(|at| one.args[*at].clone()).collect(),

            Type::Class(name, args) => {
                let parts = self.parts.get(&name.path).cloned().unwrap_or_default();
                parts.into_iter().chain(args.iter().cloned()).collect()
            }
            Type::Enum(one) => self.parts.get(&one.name).cloned().unwrap_or_default(),
            _ => Vec::new(),
        }
    }
}
