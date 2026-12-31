//! The modules that define shared unions and record conversions.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::cargo::running::together::paths::{norm_path, relative, resolve_near};
use crate::form::rust::Module;
use crate::program::Program;
use crate::source::SourceFile;
use crate::stdlib::{Direction, ROOT};
use crate::types::Named;

/// Cross-file class requests mapped to their defining local file or standard module.
#[derive(Default)]
pub struct ClassRequests {
    local: BTreeMap<PathBuf, BTreeSet<String>>,
    std: BTreeMap<String, BTreeSet<String>>,
}

impl ClassRequests {
    /// Notes one qualified foreign class path (`super::...::Class` or `__crn_std::...::Class`).
    pub fn note_one(&mut self, here: &Path, full: &str) {
        if let Some(rest) = full.strip_prefix(&format!("{ROOT}::")) {
            if let Some((module, class)) = rest.rsplit_once("::") {
                let key = module.replace("::", "/");
                self.std.entry(key).or_default().insert(class.to_owned());
            }
            return;
        }
        if let Some((path, class)) = resolve_near(here, full) {
            self.local.entry(path).or_default().insert(class);
        }
    }

    /// Notes a class by the name that the file at `here` has for it, which may be one of its own.
    pub fn note_named(&mut self, here: &Path, name: &str) {
        if name.contains("::") {
            return self.note_one(here, name);
        }
        self.local.entry(norm_path(here)).or_default().insert(name.to_owned());
    }

    /// Whether a class was noted, by the name that the file at `here` has for it.
    pub fn has(&self, here: &Path, name: &str) -> bool {
        if let Some(rest) = name.strip_prefix(&format!("{ROOT}::")) {
            let Some((module, class)) = rest.rsplit_once("::") else { return false };
            return self.has_std(&module.replace("::", "/"), class);
        }

        let (path, class) = match name.contains("::") {
            true => match resolve_near(here, name) {
                Some(found) => found,
                None => return false,
            },
            false => (norm_path(here), name.to_owned()),
        };
        self.local.get(&path).is_some_and(|all| all.contains(&class))
    }

    /// Whether a class of the standard module `key` was noted.
    pub fn has_std(&self, key: &str, class: &str) -> bool {
        self.std.get(key).is_some_and(|all| all.contains(class))
    }

    /// Notes every qualified class in `names`.
    pub fn note_all(&mut self, here: &Path, names: &BTreeSet<String>) {
        names.iter().for_each(|name| self.note_one(here, name));
    }

    /// Whether another file needs generated items for a class at `path`.
    pub fn needs(&self, path: &Path) -> bool {
        self.local.contains_key(path)
    }

    /// Extends `target` with requests targeting the file at `here`.
    pub fn share(&self, target: &mut BTreeSet<String>, here: &Path) {
        if let Some(extra) = self.local.get(&norm_path(here)) {
            target.extend(extra.iter().cloned());
        }
    }

    /// Extends `target` (accessed via `pick`) for standard module `key`.
    pub fn share_std(
        &self,
        key: &str,
        entry: &mut Arc<(Program, SourceFile)>,
        pick: impl FnOnce(&mut Program) -> &mut BTreeSet<String>,
    ) {
        if let Some(extra) = self.std.get(key) {
            pick(&mut Arc::make_mut(entry).0).extend(extra.iter().cloned());
        }
    }
}

/// The conversions requested for types defined in other modules.
#[derive(Default)]
pub struct Records {
    files: BTreeMap<PathBuf, BTreeSet<(String, Direction)>>,
    standard: BTreeMap<String, BTreeSet<(String, Direction)>>,
}

impl Records {
    /// Notes which imported classes need conversions.
    pub fn note(&mut self, program: &Program, here: &Path) {
        for (name, direction) in &program.records {
            if let Some((module, ty)) =
                name.strip_prefix("__crn_std::").and_then(|s| s.rsplit_once("::"))
            {
                let key = module.replace("::", "/");
                self.standard.entry(key).or_default().insert((ty.to_owned(), *direction));
            } else if let Some((path, class)) = resolve_near(here, name) {
                self.files.entry(path).or_default().insert((class, *direction));
            }
        }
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
    }
}

/// The defining file of each union, keyed by the types of its members.
#[derive(Default)]
pub struct Owners(BTreeMap<Vec<(PathBuf, String)>, PathBuf>);

impl Owners {
    /// Picks the first file in path order.
    pub fn note(&mut self, program: &Program, here: &Path) {
        for union in program.enums.iter().filter_map(|one| one.ty.union()) {
            let here = norm_path(here);
            let owner = self.0.entry(key(union, &here)).or_insert_with(|| here.clone());
            if here < *owner {
                *owner = here;
            }
        }
    }

    /// Re-exports each union whose definition belongs to another module.
    pub fn share(&self, program: &Program, module: &mut Module, here: &Path) {
        let here = norm_path(here);
        for (one, made) in program.enums.iter().zip(&mut module.enums) {
            if let (Some(union), Some(output)) = (one.ty.union(), &mut made.union) {
                let owner = &self.0[&key(union, &here)];
                if *owner != here {
                    output.from = Some(relative(&here, owner));
                }
            }
        }
    }
}

/// Each member's defining file and name, independent of import paths.
fn key(union: &Named, here: &Path) -> Vec<(PathBuf, String)> {
    union
        .members
        .iter()
        .map(|member| match member.key() {
            None => (PathBuf::new(), member.to_string()),
            Some(name) => {
                resolve_near(here, name).unwrap_or_else(|| (here.to_owned(), name.to_owned()))
            }
        })
        .collect()
}
