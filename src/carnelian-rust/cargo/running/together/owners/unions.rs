//! Which file defines a union that several of them have.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::cargo::running::together::owners::Places;
use crate::cargo::running::together::paths::{norm_path, resolve_near};
use crate::diagnostics::Diagnostic;
use crate::form::rust::Module;
use crate::program::Program;
use crate::types::Named;

/// The files that have each union, keyed by the types of its members.
#[derive(Default)]
pub struct Unions(BTreeMap<Vec<(PathBuf, String)>, BTreeSet<PathBuf>>);

impl Unions {
    /// Notes the unions of a file.
    pub fn note(&mut self, program: &Program, here: &Path) {
        for union in program.enums.iter().filter_map(|one| one.ty.union()) {
            let here = norm_path(here);
            self.0.entry(key(union, &here)).or_default().insert(here);
        }
    }

    /// Re-exports each union whose definition belongs to another module: the first in path order, or where `places`
    /// says.
    pub fn share(
        &self,
        program: &Program,
        module: &mut Module,
        here: &Path,
        places: &Places,
    ) -> Result<(), Vec<Diagnostic>> {
        let here = norm_path(here);
        for (one, made) in program.enums.iter().zip(&mut module.enums) {
            if let (Some(union), Some(output)) = (one.ty.union(), &mut made.union) {
                let users = &self.0[&key(union, &here)];
                let owner = places.owner(&here, users).or_else(|| users.first().cloned());
                if let Some(owner) = owner.filter(|owner| *owner != here) {
                    output.from = Some(places.path(&here, &owner)?);
                }
            }
        }
        Ok(())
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
