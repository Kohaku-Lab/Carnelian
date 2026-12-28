//! No module uses one that lies above it, and every module folder is entered through its `mod.rs`.

use std::fs;
use std::path::{Path, PathBuf};

/// From the bottom to the top. A module may use those before it.
const LAYERS: [&str; 11] = [
    "source",
    "diagnostics",
    "syntax",
    "types",
    "imports",
    "program",
    "check",
    "lower",
    "backend",
    "cargo",
    "cli",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/carnelian-rust")
}

/// The folders of modules; `bin/` holds the binary.
fn modules() -> Vec<String> {
    fs::read_dir(root())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .map(|path| path.file_name().unwrap().to_str().unwrap().to_owned())
        .filter(|name| name != "bin")
        .collect()
}

fn walk(folder: &Path, folders: &mut Vec<PathBuf>, files: &mut Vec<PathBuf>) {
    folders.push(folder.to_owned());
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            walk(&path, folders, files);
        } else if path.extension().is_some_and(|end| end == "rs") {
            files.push(path);
        }
    }
}

/// What `text`, a file of `layer`, may not say.
fn broken(layer: &str, text: &str) -> Vec<String> {
    let place = |name: &str| LAYERS.iter().position(|one| *one == name);
    let at = place(layer).unwrap();
    let mut found = Vec::new();
    if text.contains("super::super::") {
        found.push("write the path from `crate::`".to_owned());
    }
    for used in text.split("crate::").skip(1) {
        let name: String = used
            .chars()
            .take_while(|one| one.is_alphanumeric() || *one == '_')
            .collect();
        if name.is_empty() {
            found.push("one path for each `use crate::`".to_owned());
        } else if place(&name).is_some_and(|other| other > at) {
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
            assert!(folder.join("mod.rs").is_file(), "{} has no mod.rs", folder.display());
        }
        for file in files {
            let found = broken(&layer, &fs::read_to_string(&file).unwrap());
            assert!(found.is_empty(), "{}: {found:?}", file.display());
        }
    }
}
