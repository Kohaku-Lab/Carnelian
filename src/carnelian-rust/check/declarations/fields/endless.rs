//! Objects that would stand right inside of themselves, which has no end.

use std::collections::{BTreeSet, VecDeque};

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::Param;
use crate::syntax::tree::{self, Item};
use crate::types::Type;

/// A field, or a part of a variant, that has what it holds right inside of it.
#[derive(Clone)]
struct Inside {
    /// As a message says it: `Node.next`.
    path: String,
    field: Param,
    /// The class or the enum of what is there.
    holds: String,
}

impl Checker {
    /// Refuses each way of `own` fields that leads back to where it began. The first of them says so.
    pub fn refuse_endless(&mut self, module: &tree::Module) {
        let mut said = BTreeSet::new();

        for item in &module.items {
            let name = match item {
                Item::Class(one) => &one.name.text,
                Item::Enum(one) => &one.name.text,
                _ => continue,
            };

            for first in self.insides(name) {
                if !matches!(first.field.ty.bare(), Type::Own(_)) {
                    continue;
                }
                let Some(way) = self.way_back(first, name) else { continue };
                if way.iter().all(|one| !said.contains(&one.path)) {
                    self.found.extend(endless(&way, name));
                    said.extend(way.into_iter().map(|one| one.path));
                }
            }
        }
    }

    /// The shortest way from a field to a type, each step right inside of the one before.
    fn way_back(&self, first: Inside, to: &str) -> Option<Vec<Inside>> {
        let mut seen = BTreeSet::from([first.holds.clone()]);
        let mut open = VecDeque::from([vec![first]]);

        while let Some(way) = open.pop_front() {
            let at = &way.last()?.holds;
            if at == to {
                return Some(way);
            }
            for next in self.insides(at) {
                if seen.insert(next.holds.clone()) {
                    open.push_back([way.clone(), vec![next]].concat());
                }
            }
        }
        None
    }

    /// What stands right inside of a class or an enum, by its fields.
    fn insides(&self, name: &str) -> Vec<Inside> {
        let class = self.heads.get(name).filter(|head| head.is_class);
        let class = class.into_iter().map(|head| (name.to_owned(), head));
        let variants = self.variants.get(name).into_iter().flatten();
        let variants = variants.map(|(variant, head)| (format!("{name}.{variant}"), head));

        let mut all = Vec::new();
        for (of, head) in class.chain(variants) {
            // A box stands between these already.
            let is_boxed = |one: &&Param| one.boxed || one.ty.key() == Some(name);

            for field in head.params.iter().filter(|one| !is_boxed(one)) {
                let mut holds = Vec::new();
                self.held_inside(&field.ty, &mut holds);
                let path = format!("{of}.{}", field.name);
                all.extend(holds.into_iter().map(|holds| Inside {
                    path: path.clone(),
                    field: field.clone(),
                    holds,
                }));
            }
        }
        all
    }

    /// The classes and enums whose values a value of this type has right inside, without a pointer.
    fn held_inside(&self, ty: &Type, into: &mut Vec<String>) {
        match ty {
            Type::Own(inner) => match inner.bare() {
                Type::Class(name, _) => into.push(name.to_string()),
                inner => self.held_inside(inner, into),
            },
            Type::Maybe(inner) => self.held_inside(inner, into),
            Type::Tuple(parts) => parts.iter().for_each(|part| self.held_inside(part, into)),

            Type::Class(name, _) if !self.is_apart(name) => into.push(name.to_string()),
            Type::Enum(one) => into.push(one.name.clone()),
            _ => {}
        }
    }
}

/// What is wrong with a way that leads back to `name`, and both ways out.
fn endless(way: &[Inside], name: &str) -> Option<Diagnostic> {
    let first = way.first()?;
    let span = first.field.span?;
    let paths: Vec<&str> = way.iter().map(|one| one.path.as_str()).collect();
    let message = format!(
        "`{name}` would stand right inside of itself, without end: {} → {name}",
        paths.join(" → ")
    );

    let (field, held) = (&first.field.name, first.field.ty.bare().held().bare());
    // Somebody has to be able to make the first one.
    let has_none = |one: &Inside| {
        matches!(one.field.ty, Type::Maybe(_)) || matches!(one.field.ty.held(), Type::Maybe(_))
    };
    let maybe = if has_none(first) || !way.iter().any(has_none) { " | None" } else { "" };

    let wrong = Diagnostic::new(Kind::Type, span, message);
    let wrong = wrong.or("have a pointer to it", format!("{field}: {held}{maybe}"));
    Some(wrong.or("hold any number of them", format!("{field}: own list[own {held}]")))
}
