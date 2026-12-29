//! Lists the embedded standard library sources for `stdlib/registry.rs`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// Finds every standard library `.crn` file and writes `stdlib_modules.rs` into `OUT_DIR`.
fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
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

    let target = PathBuf::from(env::var("OUT_DIR").unwrap()).join("stdlib_modules.rs");
    if fs::read_to_string(&target).ok().as_deref() != Some(out.as_str()) {
        fs::write(&target, out).unwrap();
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
