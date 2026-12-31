//! The callers that need traits on classes in a single-file build.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{self, Path, PathBuf};

use crate::cargo::{path_from, Crates, Shared};
use crate::program::{is_public, Program};
use crate::source::SourceFile;
use crate::syntax::imports;
use crate::syntax::tree::Origin;

/// Notes what the files around a checked one ask of its classes, and which of those that it knows have others below
/// them.
pub fn note_nearby(program: &Program, target: &Path, crates: &mut Crates, shared: &mut Shared) {
    let Ok(target) = path::absolute(target) else { return };
    let is_asked = program.classes.iter().any(|class| is_public(&class.name));
    let is_near = |name: &str| name.starts_with("super::");
    if !is_asked && !program.others.iter().any(|class| is_near(&class.name.path)) {
        return;
    }

    // A class below may stand in a file that has nothing to do with the target.
    let used = crates.files.used.iter().filter_map(|(path, _)| path::absolute(path).ok());
    let used: Vec<PathBuf> = used.collect();
    let graph = Importers::around(&target);
    let below = graph.direct(&used);
    let users = if is_asked { graph.users(&target) } else { BTreeSet::new() };

    for path in users.union(&below).filter(|path| **path != target) {
        let Ok(text) = fs::read_to_string(path) else { continue };
        let other = SourceFile::new(path.to_string_lossy().replace('\\', "/"), &text);
        let Ok(program) = crate::program(&other, crates) else { continue };
        match users.contains(path) {
            true => shared.note_traits(&program, path),
            false => shared.note_kinds(&program, path),
        }
    }
}

/// Files that use the target directly or need one of its records through an import chain.
#[cfg(test)]
pub(super) fn importers(target: &Path) -> BTreeSet<PathBuf> {
    Importers::around(target).users(target)
}

/// The nearest project, or the file's own directory without its subdirectories.
fn search_root(target: &Path) -> (PathBuf, bool) {
    let parent = target.parent().expect("an absolute file has a directory");
    for dir in parent.ancestors() {
        if dir.join("Cargo.toml").is_file() || dir.join("pyproject.toml").is_file() {
            let src = dir.join("src");
            return (if parent.starts_with(&src) { src } else { dir.to_owned() }, true);
        }
    }
    (parent.to_owned(), false)
}

/// Reverse import edges and the files that use record conversions.
#[derive(Default)]
struct Importers {
    by_file: BTreeMap<PathBuf, Vec<PathBuf>>,
    records: BTreeSet<PathBuf>,
}

impl Importers {
    /// What the files of the project around a file take from each other.
    fn around(target: &Path) -> Self {
        let mut graph = Self::default();
        let (root, recursive) = search_root(target);
        graph.collect(&root, recursive);
        graph
    }

    /// The files that take something from one of these themselves.
    fn direct(&self, files: &[PathBuf]) -> BTreeSet<PathBuf> {
        files.iter().filter_map(|path| self.by_file.get(path)).flatten().cloned().collect()
    }

    /// Gather only paths named by imports, without following directory links.
    fn collect(&mut self, folder: &Path, recursive: bool) {
        let Ok(entries) = fs::read_dir(folder) else { return };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            let path = entry.path();

            if path.extension().is_some_and(|ext| ext == "crn")
                && (kind.is_file() || kind.is_symlink() && path.is_file())
            {
                self.index(&path);
            }

            if recursive && kind.is_dir() {
                let name = entry.file_name();
                if !matches!(
                    name.to_str(),
                    Some("target" | ".git" | "node_modules" | ".venv" | "__pycache__")
                ) {
                    self.collect(&path, true);
                }
            }
        }
    }

    /// A file with no relative imports cannot use any of its neighbours.
    fn index(&mut self, path: &Path) {
        let Ok(text) = fs::read_to_string(path) else { return };
        let relative =
            |line: &str| line.strip_prefix("from").is_some_and(|s| s.trim_start().starts_with('.'));
        let text = text.trim_start_matches('\u{feff}');
        if !text.lines().any(relative) {
            return;
        }

        for import in imports(text) {
            if import.origin == Origin::Std {
                let module = &import.path[0].text;
                // An HTTP response can also be decoded by its `json` method.
                let converts = import.names.iter().any(|n| {
                    let name = &n.name.text;
                    crate::stdlib::conversion(module, name).is_some()
                        || module == "http" && matches!(name.as_str(), "get" | "Response")
                        || module == "sqlite"
                });

                if converts {
                    self.records.insert(path.to_owned());
                }
            } else if let Ok(source) = path_from(path, &import) {
                self.by_file.entry(source).or_default().push(path.to_owned());
            }
        }
    }

    /// A record may reach `to_json(make())` without its class being named in the caller.
    fn users(mut self, target: &Path) -> BTreeSet<PathBuf> {
        let mut users = BTreeSet::new();
        let mut pending = vec![target.to_owned()];
        while let Some(path) = pending.pop() {
            let Some(callers) = self.by_file.remove(&path) else { continue };
            for caller in callers {
                if path == target || self.records.contains(&caller) {
                    users.insert(caller.clone());
                }
                pending.push(caller);
            }
        }
        users
    }
}
