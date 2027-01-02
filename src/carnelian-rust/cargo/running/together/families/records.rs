//! Which classes of a project are read and written as records, also as one of a class above them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::cargo::running::together::paths::{norm_path, resolve_near};
use crate::program::{is_public, Program};
use crate::stdlib::{Direction, ROOT};
use crate::types::Type;

/// A class, by its file and its name there. One of the library has the name of its module for a file.
pub type Place = (PathBuf, String);

/// The conversions requested for types defined in other modules.
#[derive(Default)]
pub struct Records {
    files: BTreeMap<PathBuf, BTreeSet<(String, Direction)>>,
    standard: BTreeMap<String, BTreeSet<(String, Direction)>>,
    /// Every request, also of a file for its own classes.
    asked: BTreeSet<(Place, Direction)>,
    /// The class above each one that has one.
    above: BTreeMap<Place, Place>,
    /// The classes in whose place some file has an object of one below.
    used: BTreeSet<Place>,
    /// What stands in the public fields of these classes.
    held: BTreeMap<Place, BTreeSet<Place>>,
}

impl Records {
    /// Notes which classes need conversions.
    pub fn note(&mut self, program: &Program, here: &Path) {
        self.used.extend(program.asks.used.iter().map(|name| place(here, name)));
        for (name, direction) in &program.records {
            self.ask(&place(here, name), *direction, name.contains("::"));
        }

        for class in program.classes.iter().chain(&program.others).filter(|one| !one.is_error) {
            let Some(parent) = &class.parent else { continue };
            let one = place(here, &class.name.path);
            self.above.insert(one, place(here, parent));
        }

        for class in &program.classes {
            let held = self.held.entry(place(here, &class.name.path)).or_default();
            for field in class.fields.iter().filter(|one| is_public(&one.name)) {
                named(&field.ty, &mut |name| held.extend([place(here, name)]));
            }
        }
        if !self.above.is_empty() {
            self.settle();
        }
    }

    /// Notes one request. A file knows by itself what it asks of its own classes.
    fn ask(&mut self, of: &Place, direction: Direction, is_far: bool) {
        self.asked.insert((of.clone(), direction));
        let (path, name) = of;
        if let Ok(module) = path.strip_prefix(ROOT) {
            let key = module.to_string_lossy().replace('\\', "/");
            self.standard.entry(key).or_default().insert((name.clone(), direction));
        } else if is_far {
            self.files.entry(path.clone()).or_default().insert((name.clone(), direction));
        }
    }

    /// Asks the classes below one that is written for the same, with what they hold.
    fn settle(&mut self) {
        let mut open: Vec<_> = self.asked.iter().cloned().collect();
        while let Some((one, direction)) = open.pop() {
            let below = self.above.iter().filter(|(_, above)| **above == one && self.is_open(&one));
            let below = below.map(|(name, _)| name);
            let mut more: Vec<Place> = match direction {
                Direction::ToJson => below.cloned().collect(),
                // A row has the columns of the class that the table is for.
                Direction::ToCsv => below.filter(|name| self.adds_nothing(name)).cloned().collect(),
                // What is read is of the class that is named, and SQLite gets single fields.
                _ => continue,
            };

            if direction == Direction::ToJson && self.is_member(&one) {
                more.extend(self.held.get(&one).into_iter().flatten().cloned());
            }

            for name in more {
                if !self.asked.contains(&(name.clone(), direction)) {
                    self.ask(&name, direction, true);
                    open.push((name, direction));
                }
            }
        }
    }

    /// Whether an object of a class below may stand for one of this class, or of one above it.
    fn is_open(&self, one: &Place) -> bool {
        std::iter::successors(Some(one), |of| self.above.get(*of)).any(|of| self.used.contains(of))
    }

    /// Whether a class has another one above it.
    fn is_member(&self, one: &Place) -> bool {
        self.above.contains_key(one)
    }

    /// Whether a class has just the public fields of the one above it.
    fn adds_nothing(&self, one: &Place) -> bool {
        let count = |of: &Place| self.held.get(of).map(BTreeSet::len);
        self.above.get(one).is_some_and(|above| count(one) == count(above))
    }

    /// Whether a file is needed for record conversions.
    pub fn needs(&self, path: &Path) -> bool {
        self.files.contains_key(path)
    }

    /// Adds conversions used by callers in other modules.
    pub fn share(&self, program: &mut Program, here: &Path) {
        if let Some(extra) = self.files.get(&norm_path(here)) {
            program.records.extend(extra.iter().cloned());
        }
        for (module, extra) in &self.standard {
            if let Some(entry) = program.library.get_mut(module) {
                Arc::make_mut(entry).0.records.extend(extra.iter().cloned());
            }
        }

        // What a class above asks of its kinds, wherever these are.
        let below: Vec<_> =
            program.classes.iter().filter(|one| one.parent.is_some() && !one.is_error).collect();
        let above: BTreeSet<&str> = below.iter().flat_map(|one| program.above(one)).collect();
        let is_asked = |name: &str, direction| {
            let kinds = |one: &Place| {
                std::iter::successors(Some(one), |of| self.above.get(*of))
                    .any(|of| *of == place(here, name))
            };
            self.asked.iter().any(|(one, of)| *of == direction && kinds(one))
        };

        let all = [Direction::ToJson, Direction::ToCsv];
        let found = above.iter().flat_map(|name| all.map(|direction| (*name, direction)));
        let found = found.filter(|(name, direction)| is_asked(name, *direction));
        let found: Vec<_> = found.map(|(name, direction)| (name.to_owned(), direction)).collect();
        program.records.extend(found);
    }
}

/// Where the class is that a file calls by this name.
pub fn place(here: &Path, name: &str) -> Place {
    if let Some(rest) = name.strip_prefix(&format!("{ROOT}::")) {
        if let Some((module, class)) = rest.rsplit_once("::") {
            return (Path::new(ROOT).join(module.replace("::", "/")), class.to_owned());
        }
    }
    if here.starts_with(ROOT) {
        return (here.to_owned(), name.to_owned());
    }
    resolve_near(here, name).unwrap_or_else(|| (norm_path(here), name.to_owned()))
}

/// Gives every class and enum in a type that can stand in a record.
fn named(ty: &Type, give: &mut impl FnMut(&str)) {
    match ty {
        Type::Own(item) | Type::Maybe(item) | Type::List(item) | Type::Dict(_, item) => {
            named(item, give);
        }
        Type::Class(name, _) => give(&name.path),
        Type::Enum(one) => give(&one.name),
        _ => {}
    }
}
