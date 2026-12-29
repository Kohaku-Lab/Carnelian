//! What can be said about the values of a type that is only written so far.

use crate::check::checker::Checker;
use crate::syntax::tree::TypeName;
use crate::types::Type;

/// What is so for all values of a type.
#[derive(Clone, Copy)]
pub struct Nature {
    /// Whether something in a value can change.
    pub can_change: bool,
    /// Whether a value can be the key of a dict.
    pub is_key: bool,
    /// Whether a value is so small that it is copied freely.
    pub is_plain: bool,
}

impl Nature {
    /// That of a value which holds nothing.
    const EMPTY: Nature = Nature { can_change: false, is_key: true, is_plain: true };

    /// That of a value which holds both.
    fn and(self, other: Nature) -> Nature {
        Nature {
            can_change: self.can_change || other.can_change,
            is_key: self.is_key && other.is_key,
            is_plain: self.is_plain && other.is_plain,
        }
    }

    /// That of the values of a type.
    fn of(ty: &Type) -> Nature {
        Nature { can_change: ty.can_change(), is_key: ty.is_key(), is_plain: ty.is_plain() }
    }
}

impl Checker {
    /// That of the values of an enum. `seen` are the names that led here.
    pub fn nature_of_enum(&self, name: &str, seen: &mut Vec<String>) -> Nature {
        if seen.iter().any(|one| one == name) {
            // One inside of another stands somewhere else, so it is not copied freely.
            return Nature { is_plain: false, ..Nature::EMPTY };
        }

        seen.push(name.to_owned());
        let variants = self.written_enums.get(name).into_iter().flat_map(|one| &one.variants);
        let parts = variants.flat_map(|variant| &variant.parts);
        let all = parts.fold(Nature::EMPTY, |all, part| all.and(self.nature(&part.ty, seen)));
        seen.pop();
        all
    }

    /// That of the values of a type as it is written.
    fn nature(&self, written: &TypeName, seen: &mut Vec<String>) -> Nature {
        let name = written.name.text.as_str();

        let nature =
            if name == "tuple" || matches!(written.form, crate::syntax::tree::TypeForm::Union) {
                let parts = written.args.iter();
                parts.fold(Nature::EMPTY, |all, part| all.and(self.nature(part, seen)))
            } else if self.written_enums.contains_key(name) {
                self.nature_of_enum(name, seen)
            } else if let Some(other) = self.written_types.get(name) {
                match seen.iter().any(|one| one == name) {
                    // One that leads to itself says nothing.
                    true => Nature::EMPTY,

                    false => {
                        seen.push(name.to_owned());
                        let nature = self.nature(other, seen);
                        seen.pop();
                        nature
                    }
                }
            } else {
                self.nature_of_name(name)
            };

        Nature { is_key: nature.is_key && !written.or_none, ..nature }
    }

    /// What a type is like that is no name for another one of this file.
    fn nature_of_name(&self, name: &str) -> Nature {
        if let Some(ty) = self.near_types.get(name) {
            return Nature::of(ty);
        }

        match (Type::named(name), self.enums.get(&self.full(name))) {
            (Some(ty), _) => Nature::of(&ty),
            (None, Some(one)) => Nature::of(&Type::Enum(Box::new(one.clone()))),
            (None, None) => {
                let is_foreign = self.taken_type(name).is_some();
                Nature { can_change: !is_foreign, is_key: false, is_plain: false }
            }
        }
    }
}
