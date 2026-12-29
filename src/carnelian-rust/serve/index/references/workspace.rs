//! Find direct importers that are not already open or in the dependency graph.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::serve::index::files::{uri_of, Index, Page};
use crate::source::SourceFile;

impl Index {
    /// Search workspace source files on demand; an open buffer always takes precedence.
    pub(super) fn importers(&self, source: &Page, roots: &[PathBuf], mut visit: impl FnMut(&Page)) {
        let target = Path::new(&source.file.name);
        let Some(stem) = target.file_stem().and_then(|name| name.to_str()) else { return };
        let opened = self
            .pages
            .iter()
            .filter(|(path, _)| path.is_absolute())
            .map(|(path, page)| (path.clone(), page.file.text.clone()))
            .collect();

        for path in files(roots) {
            if self.pages.contains_key(&path) {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else { continue };
            if !text.contains(stem) || !text.contains("import") {
                continue;
            }

            let file = SourceFile::new(path.to_string_lossy().replace('\\', "/"), &text);
            let (mut page, module) = Page::parse(uri_of(&path), file);
            if page.imports.iter().any(|i| page.imported(i).as_deref() == Some(target)) {
                page.check(&module, &opened);
                visit(&page);
            }
        }
    }
}

/// Workspace paths in a stable order, excluding hidden folders, links and build output.
fn files(roots: &[PathBuf]) -> BTreeSet<PathBuf> {
    let mut folders = roots.to_vec();
    let mut found = BTreeSet::new();
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(folder) else { continue };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            let path = entry.path();
            if kind.is_file() && path.extension().is_some_and(|ext| ext == "crn") {
                found.insert(path);
            }

            if kind.is_dir() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if !name.starts_with('.')
                    && !matches!(&*name, "target" | "node_modules" | "__pycache__")
                {
                    folders.push(entry.path());
                }
            }
        }
    }
    found
}
