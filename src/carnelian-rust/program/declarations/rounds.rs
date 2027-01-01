//! Which types can hold themselves.

use std::collections::BTreeSet;

use crate::program::Program;
use crate::types::Type;

impl Program {
    /// Whether an object of this file may be in itself, however far inside.
    pub fn has_rounds(&self) -> bool {
        let classes = self.classes.iter().map(|one| &one.name.path);
        classes.chain(self.enums.iter().map(|one| &one.name)).any(|one| self.holds_itself(one))
    }

    /// Whether a way from a class or an enum through what it holds comes back to it.
    pub fn holds_itself(&self, name: &str) -> bool {
        let mut open = vec![name.to_owned()];
        let mut seen = BTreeSet::new();

        while let Some(one) = open.pop() {
            for ty in self.held_by(&one) {
                let is_there = |ty: &Type| is_named(ty, name) || self.is_any(ty);
                if ty.has(&is_there) {
                    return true;
                }

                let others = self.named().filter(|other| ty.has(&|ty| is_named(ty, other)));
                open.extend(others.filter(|other| seen.insert(other.to_string())).cloned());
            }
        }
        false
    }

    /// Whether values of an enum can stand right inside of each other without an end, or something in them can.
    pub fn goes_deep(&self, name: &str) -> bool {
        let all = self.right_inside(name);
        all.contains(name) || all.iter().any(|one| self.right_inside(one).contains(one))
    }

    /// The enums whose values can stand in one of `name`, however far inside, with no pointer between.
    fn right_inside(&self, name: &str) -> BTreeSet<String> {
        let mut open = vec![name.to_owned()];
        let mut seen = BTreeSet::new();

        while let Some(one) = open.pop() {
            let mut next = Vec::new();
            self.held_by(&one).for_each(|ty| enums_in(ty, false, &mut next));
            open.extend(next.into_iter().filter(|one| seen.insert(one.clone())));
        }
        seen
    }

    /// Whether what stands here may be of any class below, which nobody knows here.
    fn is_any(&self, ty: &Type) -> bool {
        match ty {
            Type::Any(..) => true,
            Type::Class(of, _) => {
                self.parents.contains(&of.path) || self.open_errors.contains(&of.path)
            }
            _ => false,
        }
    }

    /// The names of all classes and enums that this file knows.
    fn named(&self) -> impl Iterator<Item = &String> {
        let classes = self.classes.iter().chain(&self.others).map(|one| &one.name.path);
        classes.chain(self.enums.iter().chain(&self.other_enums).map(|one| &one.name))
    }

    /// The types of the fields of a class, or of the parts of an enum.
    fn held_by<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Type> {
        let classes =
            self.classes.iter().chain(&self.others).filter(move |one| one.name.path == name);
        let enums = self.enums.iter().chain(&self.other_enums).filter(move |one| one.name == name);

        let parts = enums.flat_map(|one| &one.variants).flat_map(|one| &one.parts);
        classes.flat_map(|one| &one.fields).chain(parts).map(|one| &one.ty)
    }
}

/// Adds the enums that stand in a value of this type itself.
fn enums_in(ty: &Type, is_own: bool, to: &mut Vec<String>) {
    match ty {
        Type::Own(one) => enums_in(one, true, to),
        Type::Maybe(one) => enums_in(one, is_own, to),
        Type::Tuple(all) => all.iter().for_each(|one| enums_in(one, false, to)),

        Type::List(one) | Type::Set(one) if is_own => enums_in(one, false, to),
        Type::Dict(key, one) if is_own => {
            enums_in(key, false, to);
            enums_in(one, false, to);
        }

        Type::Enum(one) if one.members.is_empty() => to.push(one.name.clone()),
        Type::Enum(one) => one.members.iter().for_each(|one| enums_in(one, false, to)),
        _ => {}
    }
}

/// Whether a type is the class or the enum of this name.
fn is_named(ty: &Type, name: &str) -> bool {
    match ty {
        Type::Class(of, _) => of.path == name,
        Type::Enum(of) => of.name == name,
        _ => false,
    }
}
