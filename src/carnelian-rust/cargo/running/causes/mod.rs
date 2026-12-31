//! One cause representation for each error in the project, including its importing modules.

use std::path::Path;
use std::sync::Arc;

use super::together::{norm_path, resolve_near};
use crate::program::{Causes, Program};
use crate::stdlib::ROOT;

/// The defining file and error, or the absolute name of an error from the standard library.
fn key(here: &Path, name: &str) -> String {
    if name.starts_with(&format!("{ROOT}::")) {
        return name.to_owned();
    }
    let (path, class) = resolve_near(here, name).unwrap_or_else(|| (norm_path(here), name.into()));
    format!("{}::{class}", path.display())
}

/// Includes possible causes, even when they are assigned outside the defining file.
pub fn note(all: &mut Causes, program: &Program, here: &Path) {
    all.include(&program.causes, |one| key(here, one));
}

/// Gives each file the local-only error classes of the whole project.
pub fn share(all: &mut Causes, program: &mut Program, here: &Path) {
    all.settle();
    if all.local.is_empty() {
        return;
    }
    for name in program.causes.edges.keys() {
        if let Some(path) = all.local.get(&key(here, name)) {
            program.causes.local.insert(name.clone(), path.clone());
        }
    }

    for (module, entry) in &mut program.library {
        let module = module.replace('/', "::");
        for name in entry.0.causes.edges.keys().cloned().collect::<Vec<_>>() {
            if let Some(path) = all.local.get(&format!("{ROOT}::{module}::{name}")) {
                Arc::make_mut(entry).0.causes.local.insert(name, path.clone());
            }
        }
    }
}
