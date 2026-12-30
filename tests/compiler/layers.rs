//! No module uses one that lies above it, and every module folder is entered through its `mod.rs`.

use std::fs;
use std::path::{Path, PathBuf};

/// The modules from the bottom to the top. One may use those before it.
const LAYERS: [&str; 18] = [
    "source",
    "diagnostics",
    "syntax",
    "stdlib",
    "types",
    "imports",
    "contracts",
    "program",
    "check",
    "steps",
    "homes",
    "layout",
    "form",
    "lower",
    "backend",
    "cargo",
    "serve",
    "cli",
];

/// Folders of Rust that the compiler writes into files, and does not consist of.
const WRITTEN: [&str; 1] = ["sources"];

/// The folder of the compiler.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/carnelian-rust")
}

/// The names of the module folders; `bin/` holds the binary and is none.
fn modules() -> Vec<String> {
    fs::read_dir(root())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .map(|path| path.file_name().unwrap().to_str().unwrap().to_owned())
        .filter(|name| name != "bin")
        .collect()
}

/// Collects a folder with every folder and every Rust file below it.
fn walk(folder: &Path, folders: &mut Vec<PathBuf>, files: &mut Vec<PathBuf>) {
    let before = files.len();

    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            walk(&path, folders, files);
        } else if path.extension().is_some_and(|end| end == "rs") {
            files.push(path);
        }
    }

    // A folder of embedded Carnelian sources alone is no Rust module.
    if files.len() > before || !folder.starts_with(root().join("stdlib")) {
        folders.push(folder.to_owned());
    }
}

/// How high a module lies.
fn height(module: &str) -> Option<usize> {
    LAYERS.iter().position(|one| *one == module)
}

/// What `text`, a file of `layer`, may not say.
fn broken(layer: &str, text: &str) -> Vec<String> {
    let mut found = Vec::new();

    if text.contains("super::super::") {
        found.push("write the path from `crate::`".to_owned());
    }

    for path in text.split("crate::").skip(1) {
        let name: String =
            path.chars().take_while(|one| one.is_alphanumeric() || *one == '_').collect();

        if name.is_empty() {
            found.push("one path for each `use crate::`".to_owned());
        } else if height(&name) > height(layer) {
            found.push(format!("{layer} uses {name}"));
        }
    }

    found
}

#[test]
fn the_rule_finds_what_breaks_it() {
    assert_eq!(broken("syntax", "use crate::lower::Form;"), ["syntax uses lower"]);
    assert_eq!(broken("syntax", "use crate::{lower, source};").len(), 1);
    assert_eq!(broken("syntax", "use super::super::lower;").len(), 1);

    assert!(broken("lower", "use crate::syntax::Tree; use crate::VERSION;").is_empty());
}

#[test]
fn every_module_has_a_layer() {
    let mut named = LAYERS.map(str::to_owned).to_vec();
    let mut there = modules();
    named.sort();
    there.sort();

    assert_eq!(there, named);
}

#[test]
fn every_module_uses_only_what_lies_below_it() {
    for layer in modules() {
        let (mut folders, mut files) = (Vec::new(), Vec::new());
        walk(&root().join(&layer), &mut folders, &mut files);

        for folder in folders {
            let mut names = folder.iter().map(|name| name.to_str().unwrap());
            if names.any(|name| WRITTEN.contains(&name)) {
                continue;
            }

            assert!(folder.join("mod.rs").is_file(), "{} has no mod.rs", folder.display());
        }

        for file in files {
            let found = broken(&layer, &fs::read_to_string(&file).unwrap());
            assert!(found.is_empty(), "{}: {found:?}", file.display());
        }
    }
}
