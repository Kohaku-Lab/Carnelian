//! What is known about the names of a function, for those who write its lines more nicely.

use std::collections::HashSet;

use crate::form::plain::Plain;
use crate::homes::Home;
use crate::program::Program;
use crate::steps::Kind;
use crate::types::Type;

/// The names of a function by what they are.
#[derive(Clone, Debug, Default)]
pub struct Known {
    /// The cases of the error type of the function, each with its path. `?` turns an error into them.
    pub cases: HashSet<String>,
    /// The names whose end nobody can notice.
    pub quiet: HashSet<String>,
    /// The names of lists.
    pub lists: HashSet<String>,
    /// The names that stay when their value is used, because it is copied.
    pub copied: HashSet<String>,
}

impl Known {
    /// Those of a function whose lines are written.
    pub fn new(plain: &Plain<'_>) -> Self {
        let mut known = Self { cases: plain.cases().into_iter().collect(), ..Self::default() };

        for (slot, kept) in plain.body.slots.iter().enumerate() {
            let name = plain.names.of(slot).to_owned();
            let home = plain.homes.kinds[slot];
            let is_lent = matches!(home, Home::View(_) | Home::Change(_));

            if matches!(kept.ty.bare(), Type::List(_)) {
                known.lists.insert(name.clone());
            }

            let is_value = kept.kind == Kind::Value;
            if is_value && (matches!(home, Home::View(_)) || kept.ty.is_plain()) {
                known.copied.insert(name.clone());
            }
            let is_quiet = is_lent || is_data(plain.program, &kept.ty, &mut HashSet::new());
            if kept.kind == Kind::Walk || (is_value && is_quiet) {
                known.quiet.insert(name);
            }
        }
        known
    }
}

/// Whether a value is only data, which goes away without a sign.
fn is_data(program: &Program, ty: &Type, seen: &mut HashSet<String>) -> bool {
    match ty {
        Type::Rust(_) | Type::Any(..) | Type::Function(_) | Type::Param(_) | Type::Broken => false,
        Type::List(one) | Type::Set(one) | Type::Maybe(one) | Type::Own(one) => {
            is_data(program, one, seen)
        }
        Type::Dict(key, one) => is_data(program, key, seen) && is_data(program, one, seen),
        Type::Tuple(parts) => parts.iter().all(|part| is_data(program, part, seen)),

        Type::Distinct(_, base) => is_data(program, base, seen),

        Type::Class(id, args) => {
            if !seen.insert(id.path.clone()) {
                return true;
            }

            let mut all = program.classes.iter().chain(&program.others);
            let class = all.find(|one| one.name.path == id.path);
            args.iter().all(|arg| is_data(program, arg, seen))
                && class.is_some_and(|one| {
                    one.fields.iter().all(|field| is_data(program, &field.ty, seen))
                })
        }

        Type::Enum(id) => {
            if !seen.insert(id.name.clone()) {
                return true;
            }

            let mut all = program.enums.iter().chain(&program.other_enums);
            let parts = all.find(|one| one.name == id.name).map(|one| &one.variants);

            id.members.iter().all(|one| is_data(program, one, seen))
                && (parts.is_some() || !id.members.is_empty())
                && parts
                    .into_iter()
                    .flatten()
                    .flat_map(|one| &one.parts)
                    .all(|part| is_data(program, &part.ty, seen))
        }

        _ => true,
    }
}
