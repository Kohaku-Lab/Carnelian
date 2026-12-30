//! The modules that define shared unions and record conversions.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::together::{norm_path, relative, resolve_near};
use crate::lower::forms::Module;
use crate::program::Program;
use crate::stdlib::Direction;
use crate::types::Named;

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
