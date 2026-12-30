//! Scanning nearby `.crn` files so single-file builds emit needed cross-file `any` traits.

use std::fs;
use std::path::{self, Path, PathBuf};

use crate::cargo::{Crates, Shared};
use crate::source::SourceFile;

/// Scans nearby `.crn` files that mention `target` so `any` traits needed by subclasses are emitted.
pub fn note_nearby_subclasses(target: &Path, crates: &mut Crates, shared: &mut Shared) {
    let Some(stem) = target.file_stem().and_then(|s| s.to_str()) else {
        return;
    };
    let root = search_root(target);
    let mut files = Vec::new();
    collect_crn_files(&root, &mut files);
    let target_canon = fs::canonicalize(target).ok();

    for path in files {
        if target_canon.is_some() && fs::canonicalize(&path).ok() == target_canon {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };

        if !text.contains(stem)
            && !["std.json", "std.csv", "std.http"].iter().any(|m| text.contains(m))
        {
            continue;
        }
        let other = SourceFile::new(path.display().to_string().replace('\\', "/"), &text);
        if let Ok(program) = crate::program(&other, crates) {
            shared.note_traits(&program, &path);
        }
    }
}

/// Picks the folder to scan for subclasses: the project manifest root, cwd for relative paths, or parent.
fn search_root(target: &Path) -> PathBuf {
    let parent = target.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let start = path::absolute(parent).unwrap_or_else(|_| parent.to_path_buf());

    for dir in start.ancestors() {
        if dir.join("Cargo.toml").is_file() || dir.join("pyproject.toml").is_file() {
            let src = dir.join("src");
            if start.starts_with(&src) {
                return src;
            }
            return dir.to_path_buf();
        }
    }

    if target.is_relative() {
        return PathBuf::from(".");
    }
    parent.to_path_buf()
}

/// Collects `.crn` files under `dir`, skipping build and version-control folders.
fn collect_crn_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !matches!(name, "target" | ".git" | "node_modules" | ".venv" | "__pycache__") {
                collect_crn_files(&path, out);
            }
        } else if path.extension().is_some_and(|ext| ext == "crn") {
            out.push(path);
        }
    }
}
