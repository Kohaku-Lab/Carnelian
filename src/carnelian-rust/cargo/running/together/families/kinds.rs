//! Which classes of a project are a kind of others, and what that asks of them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use crate::cargo::running::together::owners::ClassRequests;
use crate::diagnostics::{Diagnostic, Kind};
use crate::layout::{exact_name, goes_between_threads, kind_name, type_name};
use crate::program::{Class, Program};
use crate::types::Type;

/// What all files together know of the classes that others are a kind of.
#[derive(Default)]
pub struct Families {
    /// The classes that others are a kind of.
    parents: ClassRequests,
    /// The same for errors, which are values and have no pointer.
    errors: ClassRequests,
    /// The errors that get a cause in some file.
    caused: ClassRequests,
    /// The errors whose cause some file clears.
    cleared: ClassRequests,
    /// The classes in whose place some file has an object of one below.
    used: ClassRequests,
    /// The names of what some file asks an object for that belongs to its class.
    of_class: BTreeSet<String>,
    /// For each trait that Rust derives the classes whose part in others needs it.
    derived: BTreeMap<String, ClassRequests>,
    /// The classes above one with parts, whose pointers all know the names for these.
    rooted: ClassRequests,
    /// The classes above one whose objects stay on one thread.
    staying: ClassRequests,
}

impl Families {
    /// Notes what a file knows of them.
    pub fn note(&mut self, program: &Program, here: &Path) {
        program.asks.used.iter().for_each(|name| self.used.note_named(here, name));
        self.of_class.extend(program.asks.of_class.iter().cloned());
        for class in &program.classes {
            let taken = compared(class);
            taken.for_each(|name| self.used.note_named(here, name));
        }

        let all = || program.classes.iter().chain(&program.others);
        let above = all().filter(|one| one.is_error).filter_map(|one| one.parent.as_ref());
        above.for_each(|parent| self.errors.note_named(here, parent));
        program.causes.caused.iter().for_each(|name| self.caused.note_named(here, name));
        program.causes.cleared.iter().for_each(|name| self.cleared.note_named(here, name));

        for class in all().filter(|one| !one.is_error) {
            if let Some(parent) = &class.parent {
                self.parents.note_named(here, parent);
            }

            for name in class.derives.iter().filter(|_| class.parent.is_some()) {
                let wanted = self.derived.entry(name.clone()).or_default();
                program.above(class).for_each(|of| wanted.note_named(here, of));
            }
            let ty = Type::Class(class.name.clone(), Vec::new());
            if class.parent.is_some() && !goes_between_threads(program, &ty) {
                program.above(class).for_each(|of| self.staying.note_named(here, of));
            }
            if class.owns_parts() {
                program.above(class).for_each(|of| self.rooted.note_named(here, of));
            }
        }
    }

    /// Whether any object stands in the place of one of a class above.
    pub fn is_there(&self) -> bool {
        self.parents.meets(&self.used)
    }

    /// Whether an object of a class below one stands in its place somewhere, by the name that a file has for it.
    fn is_open(&self, here: &Path, name: &str) -> bool {
        self.parents.has(here, name) && self.used.has(here, name)
    }

    /// Whether another file has a kind of a class at `path`.
    pub fn needs(&self, path: &Path) -> bool {
        self.parents.needs(path) || self.errors.needs(path)
    }

    /// The types of a file with a name that Rust uses for a class which others are a kind of, wherever these are.
    pub fn clashes(&self, program: &Program, here: &Path) -> Vec<Diagnostic> {
        let classes = program.classes.iter().map(|one| (one.name.path.as_str(), one.span));
        let enums = program.enums.iter().map(|one| (one.name.as_str(), one.span));
        let traits = program.traits.iter().map(|one| (one.name.as_str(), one.span));
        let all: Vec<_> = classes.chain(enums).chain(traits).collect();

        let parents = program.classes.iter().filter(|one| self.is_open(here, &one.name.path));
        let found = parents.flat_map(|class| {
            let names = [exact_name(&class.name), kind_name(&class.name)];
            let used = all.iter().filter(move |(name, _)| names.contains(&type_name(name)));
            used.map(|(name, span)| {
                let what = format!("`{}`, which others are a kind of", class.name);
                let message = format!("`{name}` is used by Rust for {what}");
                Diagnostic::new(Kind::Type, *span, message).or("rename it", format!("My{name}"))
            })
        });
        found.collect()
    }

    /// Tells a program what holds for the classes that it knows.
    pub fn share(&self, program: &mut Program, here: &Path) {
        program.asks.of_class.clone_from(&self.of_class);
        let is_above = |name: &str| self.parents.has(here, name) || self.errors.has(here, name);
        program.extended = named(program, is_above);
        let is_open = |name: &str| self.errors.has(here, name) && self.used.has(here, name);
        program.open_errors = named(program, is_open);
        program.parents = named(program, |name| self.is_open(here, name));
        if !program.parents.is_empty() {
            let parents = Arc::new(program.parents.clone());
            program.functions_mut().for_each(|one| one.parents = parents.clone());
        }

        let is_rooted = |class: &&Class| {
            let mut line = std::iter::once(class.name.path.as_str()).chain(program.above(class));
            line.any(|of| self.rooted.has(here, of) && program.parents.contains(of))
        };
        let all = program.classes.iter().chain(&program.others).filter(is_rooted);
        program.rooted = all.map(|one| one.name.path.clone()).collect();

        let stays = |name: &str| self.staying.has(here, name) && program.parents.contains(name);
        program.staying = named(program, stays);

        for (name, wanted) in &self.derived {
            for class in program.classes.iter_mut().chain(&mut program.others) {
                if wanted.has(here, &class.name.path) && !class.derives.contains(name) {
                    class.derives.push(name.clone());
                }
            }
        }

        self.share_errors(program, here);
    }

    /// Error families and library classes requested by any file of this project.
    fn share_errors(&self, program: &mut Program, here: &Path) {
        let caused = named(program, |name| self.caused.has(here, name));
        program.causes.caused.extend(caused);
        let cleared = named(program, |name| self.cleared.has(here, name));
        program.causes.cleared.extend(cleared);

        for (key, entry) in &mut program.library {
            let caused = named(&entry.0, |name| self.caused.has_std(key, name));
            if !caused.is_subset(&entry.0.causes.caused) {
                Arc::make_mut(entry).0.causes.caused.extend(caused);
            }

            let cleared = named(&entry.0, |name| self.cleared.has_std(key, name));
            if !cleared.is_subset(&entry.0.causes.cleared) {
                Arc::make_mut(entry).0.causes.cleared.extend(cleared);
            }

            let is_open =
                |name: &str| self.parents.has_std(key, name) && self.used.has_std(key, name);
            let found = named(&entry.0, is_open);
            if found != entry.0.parents {
                let extended = named(&entry.0, |name| self.parents.has_std(key, name));
                let one = &mut Arc::make_mut(entry).0;
                (one.parents, one.extended) = (found, extended);
            }
        }
    }
}

/// The classes above that the methods take with which a class compares itself.
fn compared(class: &Class) -> impl Iterator<Item = &str> {
    let methods = class.methods.iter().filter(|one| one.above_of.is_none());
    let methods = methods.filter(|one| ["__eq__", "__lt__", "__le__"].contains(&one.name.as_str()));
    let taken = methods.filter_map(|one| one.params.first()?.ty.key());
    taken.filter(|name| *name != class.name.path)
}

/// The classes of a program for which this holds.
pub fn named(program: &Program, holds: impl Fn(&str) -> bool) -> BTreeSet<String> {
    let all = program.classes.iter().chain(&program.others).map(|one| &one.name.path);
    all.filter(|name| holds(name)).cloned().collect()
}
