//! Where one file of a project is, as another one says it.

use std::path::{self, Component, Path, PathBuf};

use crate::layout::module_name as rust_module;

/// Resolves a `super::...::Class` path relative to `here` into its normalized `.crn` path and class name.
pub fn resolve_near(here: &Path, full: &str) -> Option<(PathBuf, String)> {
    let parts: Vec<&str> = full.split("::").collect();
    let (&class, module) = parts.split_last()?;
    let ups = module.iter().take_while(|part| **part == "super").count();
    if ups == 0 || ups == module.len() {
        return None;
    }

    let mut folder = here.parent().unwrap_or(Path::new("")).to_owned();
    for _ in 0..(ups - 1) {
        if !folder.pop() {
            folder.push("..");
        }
    }

    for part in &module[ups..] {
        folder.push(part);
    }
    folder.set_extension("crn");
    Some((norm_path(&folder), class.to_owned()))
}

/// The whole path of a file without `.` and `..`, so that every way to write it gives the same.
pub fn norm_path(path: &Path) -> PathBuf {
    let whole = path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let mut out = PathBuf::new();

    for part in whole.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other),
        }
    }
    out
}

/// The Rust path from a file to another file of the same program.
pub fn relative(here: &Path, owner: &Path) -> String {
    let (here, there) = (parts(here), parts(owner));
    let shared = here.iter().zip(&there).take_while(|(a, b)| a == b).count();
    let up = "super::".repeat(here.len() - shared + 1);
    let down = there[shared..].iter().map(|part| rust_module(part));

    let stem = rust_module(&owner.file_stem().unwrap_or_default().to_string_lossy());
    up + &down.chain([stem]).collect::<Vec<_>>().join("::")
}

/// The way from a file to another one, as the names of its classes and functions have it.
pub fn between(here: &Path, owner: &Path) -> String {
    let (here, there) = (parts(here), parts(owner));
    let shared = here.iter().zip(&there).take_while(|(a, b)| a == b).count();
    let up = "super::".repeat(here.len() - shared + 1);
    let stem = owner.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    up + &there[shared..].iter().cloned().chain([stem]).collect::<Vec<_>>().join("::")
}

/// The folders that lead to a file.
pub fn parts(path: &Path) -> Vec<String> {
    let folders = path.parent().into_iter().flat_map(Path::components);
    let named = folders.filter(|part| !matches!(part, Component::CurDir));
    named.map(|part| part.as_os_str().to_string_lossy().into_owned()).collect()
}
