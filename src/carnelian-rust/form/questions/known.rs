//! What is known about the names of a function, for those who write its lines more nicely.

use std::collections::HashSet;

use crate::form::plain::Plain;
use crate::homes::{Home, Layer};
use crate::layout::{self, data_name, handle_name, method_name};
use crate::program::Program;
use crate::steps::{Body, Does, Kind, Line, Slot, Step};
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
    /// Lists whose elements can be copied without running user code.
    pub copyable_lists: HashSet<String>,
    /// Whether the function uses signs only on numbers, texts and collections.
    pub has_plain_signs: bool,
    /// The names of handles to objects.
    pub handles: HashSet<String>,
    /// The names of optional ones.
    pub optional_handles: HashSet<String>,
    /// The classes in Rust that have no type parameters, by their data and by their handles.
    pub typed: HashSet<String>,
    /// The names that stay when their value is used, because it is copied.
    pub copied: HashSet<String>,
    /// The names of what nobody changes as long as they are there.
    pub fixed: HashSet<String>,
    /// The functions and methods of the program that give a text of their own.
    pub texts: HashSet<String>,
}

impl Known {
    /// Those of a function whose lines are written.
    pub fn new(plain: &Plain<'_>) -> Self {
        let mut known = Self { cases: plain.cases().into_iter().collect(), ..Self::default() };
        let all = plain.program.classes.iter().chain(&plain.program.others);
        for class in all.filter(|class| class.generics.is_empty()) {
            known.typed.extend([data_name(&class.name), handle_name(&class.name)]);
        }

        known.has_plain_signs =
            !plain.body.lines.iter().any(|line| has_own_signs(plain.body, line));

        for (slot, kept) in plain.body.slots.iter().enumerate() {
            let name = plain.names.of(slot).to_owned();
            let home = plain.homes.kinds[slot];
            let is_lent = matches!(home, Home::View(_) | Home::Change(_));

            if let Type::List(item) = kept.ty.bare() {
                known.lists.insert(name.clone());
                if simple_copy(item, plain.program) {
                    known.copyable_lists.insert(name.clone());
                }
            }

            let is_shared = matches!(
                home,
                Home::Shared | Home::View(Layer::Pointer) | Home::Change(Layer::Pointer)
            );
            let is_object = |ty: &Type| matches!(ty, Type::Class(name, _) if !name.is_error);
            if is_shared && is_object(kept.ty.bare()) {
                let is_optional = matches!(kept.ty, Type::Maybe(_));
                let all =
                    if is_optional { &mut known.optional_handles } else { &mut known.handles };
                all.insert(name.clone());
            }

            let is_value = kept.kind == Kind::Value;
            if is_value && (matches!(home, Home::View(_)) || kept.ty.is_plain()) {
                known.copied.insert(name.clone());
            }
            let is_quiet = is_lent || quiet(plain.program, &kept.ty);
            if kept.kind == Kind::Walk || (is_value && is_quiet) {
                known.quiet.insert(name);
            }
        }
        (known.fixed, known.texts) = (fixed(plain), texts(plain));
        known
    }
}

/// The functions that give a text of their own, where nothing else that is called here has the same name.
fn texts(plain: &Plain<'_>) -> HashSet<String> {
    let all = plain.program.all_functions().map(|(one, class)| {
        let name = if class.is_some() { method_name(&one.name) } else { layout::name(&one.name) };
        let is_text = one.gives == Type::Str && one.lent.is_none() && !one.yields && !one.is_async;
        (name, is_text)
    });
    let (texts, others): (Vec<_>, Vec<_>) = all.partition(|(_, is_text)| *is_text);

    let mut names: HashSet<String> = texts.into_iter().map(|(name, _)| name).collect();
    others.iter().for_each(|(name, _)| _ = names.remove(name));
    plain.body.lines.iter().for_each(|line| without_foreign(line, &mut names));
    names
}

/// Leaves out the names of what a line calls of a crate.
fn without_foreign(line: &Line, names: &mut HashSet<String>) {
    if let Step::Call { does, .. } | Step::Try { does, .. } = &line.step {
        if let Does::Crate(call) = does.itself() {
            let name = format!("{:?}", call.name);
            names.retain(|one| !name.contains(one.as_str()));
        }
    }
    let below = line.step.below().into_iter().flatten();
    below.for_each(|line| without_foreign(line, names));
}

/// The names of what nobody changes, where no other slot has the same one.
fn fixed(plain: &Plain<'_>) -> HashSet<String> {
    let slots = 0..plain.body.slots.len();
    let changes = |slot: &usize| {
        let is_lent = matches!(plain.homes.kinds[*slot], Home::Change(_));
        is_lent || plain.body.slots[*slot].changes || plain.changes(*slot)
    };

    let (changed, others): (Vec<Slot>, Vec<Slot>) = slots.partition(changes);
    let changed: HashSet<&str> = changed.iter().map(|slot| plain.names.of(*slot)).collect();
    let names = others.iter().map(|slot| plain.names.of(*slot));
    names.filter(|name| !changed.contains(name)).map(str::to_owned).collect()
}

/// Whether a line, or one below it, uses a sign on a type of a crate, which says itself what signs it has.
fn has_own_signs(body: &Body, line: &Line) -> bool {
    let is_foreign = |slot: &Slot| matches!(body.slots[*slot].ty.bare(), Type::Rust(_));
    if let Step::Call { does: Does::Compute(_), args, .. } = &line.step {
        return args.iter().any(is_foreign);
    }
    line.step.below().into_iter().flatten().any(|line| has_own_signs(body, line))
}

/// Whether cloning an element only copies a number, text or a generated handle.
fn simple_copy(item: &Type, program: &Program) -> bool {
    match item {
        Type::Int | Type::Float | Type::Bool | Type::Str | Type::Bytes | Type::Sized(_) => true,
        Type::Class(name, _) if !name.is_error => {
            program.classes.iter().chain(&program.others).any(|one| one.name == *name)
        }
        _ => false,
    }
}

/// Whether dropping a local value before cleanup has no observable effect.
pub fn quiet(program: &Program, ty: &Type) -> bool {
    is_data(program, ty, &mut HashSet::new())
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

        // Nobody sees here what one below it has.
        Type::Class(..) if program.has_kinds(ty) => false,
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
