//! Which errors of a project stay on one thread, agreed on by all its files.

use std::path::Path;
use std::sync::Arc;

use crate::cargo::running::together::paths::{norm_path, resolve_near};
use crate::program::{Causes, Program};
use crate::stdlib::ROOT;

/// The defining file and error, or the absolute name of an error from the standard library.
fn key(here: &Path, name: &str) -> String {
    if name == "ParseError" || name.starts_with(&format!("{ROOT}::")) {
        return name.to_owned();
    }
    let (path, class) = resolve_near(here, name).unwrap_or_else(|| (norm_path(here), name.into()));
    format!("{}::{class}", path.display())
}

/// Adds what one file knows about the causes of each error.
pub fn note(all: &mut Causes, program: &Program, here: &Path) {
    all.include(&program.causes, |one| key(here, one));
    let own = &program.causes;
    let stored = own.caused.intersection(&own.cleared).filter(|name| own.local.contains_key(*name));
    all.caused.extend(stored.map(|name| key(here, name)));
}

/// Gives a file the errors of the whole project that stay on one thread.
pub fn share(all: &mut Causes, program: &mut Program, here: &Path) {
    all.settle();
    for (function, sites) in &program.causes.assignments {
        if all.needed.contains(&key(here, function)) {
            program.causes.concrete.extend(sites);
        }
    }

    program.needs.recorded |= all.records();
    if all.local.is_empty() {
        return;
    }
    if let Some(path) = all.local.get("ParseError") {
        program.needs.local_parse = true;
        program.causes.local.insert("ParseError".to_owned(), path.clone());
    }

    for name in program.causes.edges.keys() {
        let identifier = key(here, name);
        if let Some(path) = all.local.get(&identifier) {
            program.causes.local.insert(name.clone(), path.clone());
        }
        if all.caused.contains(&identifier) {
            program.causes.caused.insert(name.clone());
            program.causes.cleared.insert(name.clone());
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
