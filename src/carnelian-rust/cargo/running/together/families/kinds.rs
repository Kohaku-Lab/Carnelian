//! Which classes of a project are a kind of others, and what that asks of them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use crate::cargo::running::together::owners::ClassRequests;
use crate::diagnostics::{Diagnostic, Kind};
use crate::layout::{exact_name, goes_between_threads, kind_name, type_name};
use crate::program::{Class, Program};
use crate::types::Type;

/// What all files together know of the classes that others are a kind of. An error is a value of its own.
#[derive(Default)]
pub struct Families {
    /// The classes that others are a kind of.
    parents: ClassRequests,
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
        for class in program.classes.iter().chain(&program.others).filter(|one| !one.is_error) {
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

    /// Whether any class is a kind of another one.
    pub fn is_there(&self) -> bool {
        self.parents.is_there()
    }

    /// Whether another file has a kind of a class at `path`.
    pub fn needs(&self, path: &Path) -> bool {
        self.parents.needs(path)
    }

    /// The types of a file with a name that Rust uses for a class which others are a kind of, wherever these are.
    pub fn clashes(&self, program: &Program, here: &Path) -> Vec<Diagnostic> {
        let classes = program.classes.iter().map(|one| (one.name.path.as_str(), one.span));
        let enums = program.enums.iter().map(|one| (one.name.as_str(), one.span));
        let traits = program.traits.iter().map(|one| (one.name.as_str(), one.span));
        let all: Vec<_> = classes.chain(enums).chain(traits).collect();

        let parents = program.classes.iter().filter(|one| self.parents.has(here, &one.name.path));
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
        program.parents = named(program, |name| self.parents.has(here, name));
        if !program.parents.is_empty() {
            let parents = Arc::new(program.parents.clone());
            program.functions_mut().for_each(|one| one.parents = parents.clone());
        }

        let is_rooted = |class: &&Class| {
            let mut line = std::iter::once(class.name.path.as_str()).chain(program.above(class));
            line.any(|of| self.rooted.has(here, of))
        };
        let all = program.classes.iter().chain(&program.others).filter(is_rooted);
        program.rooted = all.map(|one| one.name.path.clone()).collect();

        program.staying = named(program, |name| self.staying.has(here, name));

        for (name, wanted) in &self.derived {
            for class in program.classes.iter_mut().chain(&mut program.others) {
                if wanted.has(here, &class.name.path) && !class.derives.contains(name) {
                    class.derives.push(name.clone());
                }
            }
        }

        for (key, entry) in &mut program.library {
            let found = named(&entry.0, |name| self.parents.has_std(key, name));
            if found != entry.0.parents {
                Arc::make_mut(entry).0.parents = found;
            }
        }
    }
}

/// The classes of a program for which this holds.
fn named(program: &Program, holds: impl Fn(&str) -> bool) -> BTreeSet<String> {
    let all = program.classes.iter().chain(&program.others).map(|one| &one.name.path);
    all.filter(|name| holds(name)).cloned().collect()
}
