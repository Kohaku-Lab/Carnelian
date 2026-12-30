//! The callers that need traits on classes in a single-file build.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{self, Path, PathBuf};

use crate::cargo::{path_from, Crates, Shared};
use crate::source::SourceFile;
use crate::syntax::imports;
use crate::syntax::tree::Origin;

/// Check direct importers and record conversions that reach the module through a factory.
pub fn note_nearby_subclasses(target: &Path, crates: &mut Crates, shared: &mut Shared) {
    let Ok(target) = path::absolute(target) else { return };
    for path in importers(&target) {
        let Ok(text) = fs::read_to_string(&path) else { continue };
        let other = SourceFile::new(path.to_string_lossy().replace('\\', "/"), &text);
        if let Ok(program) = crate::program(&other, crates) {
            shared.note_traits(&program, &path);
        }
    }
}

/// Files that use the target directly or need one of its records through an import chain.
pub(super) fn importers(target: &Path) -> BTreeSet<PathBuf> {
    let mut graph = Importers::default();
    let (root, recursive) = search_root(target);
    graph.collect(&root, recursive);
    graph.users(target)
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
