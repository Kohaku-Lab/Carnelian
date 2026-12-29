//! Lists the sources that the compiler brings along: the standard library for `stdlib/registry.rs`, and the crate
//! `carnelian-std` for `cargo/library.rs`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// Writes both lists into `OUT_DIR`.
fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    modules(&manifest);
    library(&manifest);
}

/// Writes every `.crn` file of the standard library into `stdlib_modules.rs`.
fn modules(manifest: &Path) {
    let root = manifest.join("src/carnelian-rust/stdlib");
    println!("cargo:rerun-if-changed={}", root.display());

    let mut found = Vec::new();
    collect(&root, &root, &mut found);
    found.sort();

    let mut out = String::from("const MODULES: &[(&str, &str)] = &[\n");
    for name in found {
        out.push_str(&format!(
            "    (\"{name}\", include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/src/carnelian-rust/stdlib/{name}.crn\"))),\n"
        ));
    }
    out.push_str("];\n");

    write("stdlib_modules.rs", &out);
}

/// Writes the files of `carnelian-std` into `library_files.rs`. A package from crates.io has none, and asks for the
/// crate from there.
fn library(manifest: &Path) {
    let root = manifest.join("src/carnelian-std");
    println!("cargo:rerun-if-changed={}", root.display());
    println!("cargo:rerun-if-changed={}", root.join("Cargo.toml").display());

    let mut found = Vec::new();
    rust_files(&root, &mut found);
    found.sort();

    let mut out = String::from("const FILES: &[(&str, &str)] = &[\n");
    if let Ok(text) = fs::read_to_string(root.join("Cargo.toml")) {
        out.push_str(&format!("    (\"Cargo.toml\", {:?}),\n", alone(&text)));
    }
    for path in found {
        let name = path.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        if !name.ends_with("tests.rs") {
            out.push_str(&format!("    ({name:?}, include_str!({:?})),\n", path.to_string_lossy()));
        }
    }
    out.push_str("];\n");
    write("library_files.rs", &out);
}

/// The `Cargo.toml` of a member of the workspace, for a package without one around it.
fn alone(text: &str) -> String {
    let lines = text.lines().filter_map(|line| match line.strip_suffix(".workspace = true") {
        Some("version") => Some(format!("version = {:?}", env::var("CARGO_PKG_VERSION").unwrap())),
        Some("edition") => Some("edition = \"2021\"".to_owned()),
        Some(_) => None,
        None => Some(line.to_owned()),
    });
    let lines: Vec<String> = lines.collect();
    format!("{}\n\n[workspace]\n", lines.join("\n"))
}

/// Collects every Rust file below `folder`.
fn rust_files(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };

    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            println!("cargo:rerun-if-changed={}", path.display());
            rust_files(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            println!("cargo:rerun-if-changed={}", path.display());
            found.push(path);
        }
    }
}

/// Writes a file into `OUT_DIR`, unless it is there already.
fn write(name: &str, text: &str) {
    let target = PathBuf::from(env::var("OUT_DIR").unwrap()).join(name);
    if fs::read_to_string(&target).ok().as_deref() != Some(text) {
        fs::write(&target, text).unwrap();
    }
}

/// Collects every `.crn` module below `folder`, skipping `stdlib/tests/`.
fn collect(root: &Path, folder: &Path, found: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };

    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if folder == root && path.file_name().is_some_and(|name| name == "tests") {
                continue;
            }
            println!("cargo:rerun-if-changed={}", path.display());
            collect(root, &path, found);
            continue;
        }

        if path.extension().is_some_and(|ext| ext == "crn") {
            println!("cargo:rerun-if-changed={}", path.display());
            let rel = path.strip_prefix(root).unwrap().with_extension("");
            found.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}
