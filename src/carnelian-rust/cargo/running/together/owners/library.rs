//! Which file has a module of the standard library, and the types for what errors keep of those before them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::cargo::running::together::owners::Places;
use crate::cargo::running::together::paths::{norm_path, relative};
use crate::form::rust::{Module, Standard};
use crate::program::Program;
use crate::stdlib::ROOT;

/// The files that use each module of the library, and those that were written with one.
#[derive(Default)]
pub struct Modules {
    users: BTreeMap<String, BTreeSet<PathBuf>>,
    written: BTreeMap<String, PathBuf>,
    contexts: Option<PathBuf>,
}

impl Modules {
    /// Notes which modules a file uses.
    pub fn note(&mut self, program: &Program, here: &Path) {
        for key in program.library.keys() {
            self.users.entry(key.clone()).or_default().insert(norm_path(here));
        }
    }

    /// Takes the modules from a file that another one has, and says where they are.
    pub fn share(
        &self,
        program: &mut Program,
        here: &Path,
        places: &Places,
    ) -> BTreeMap<String, Standard> {
        let here = norm_path(here);
        let mut shared = BTreeMap::new();

        program.library.retain(|key, _| {
            let planned = self.users.get(key).and_then(|users| places.owner(&here, users));
            let owner = planned.as_ref().or(self.written.get(key)).filter(|one| **one != here);
            let Some(owner) = owner else { return true };

            let module = key.replace('/', "::");
            let path = format!("{}::{ROOT}::{module}", relative(&here, owner));
            shared.insert(key.clone(), Standard::Shared(path));
            false
        });
        shared
    }

    /// Notes the modules that a file was written with.
    pub fn wrote(&mut self, program: &Program, here: &Path) {
        let all = program.library.keys().map(|key| (key.clone(), norm_path(here)));
        self.written.extend(all);
    }

    /// Says to a file who has the types for the errors before one.
    pub fn share_contexts(&mut self, module: &mut Module, here: &Path, places: &Places) {
        if !module.needs.contexts {
            return;
        }

        let here = norm_path(here);
        let first = self.contexts.get_or_insert_with(|| here.clone());
        let owner = places.owner(&here, &places.files()).unwrap_or(first.clone());
        module.context_owner = (owner != here).then(|| relative(&here, &owner));
    }
}
