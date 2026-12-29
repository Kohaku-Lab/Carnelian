//! The module that defines each union shared by files of one program.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::together::{norm_path, relative, resolve_near};
use crate::lower::forms::Module;
use crate::program::Program;
use crate::types::Named;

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
