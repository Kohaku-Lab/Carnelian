//! What rustdoc says about a crate.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::Path;

use crate::cargo::crates::metadata::{cargo, Package};
use crate::cargo::crates::{cache, failed};
use crate::imports::{Api, Missing};

/// What a crate offers. The project in `project` uses it, and calls it `known_as`.
pub fn api(package: &Package, project: &Path, known_as: &str) -> Result<Api, Missing> {
    let name = &package.library;
    let mut hasher = DefaultHasher::new();
    (&package.id, &package.features, crate::VERSION).hash(&mut hasher);
    let folder = cache().join(format!("{name}-{:016x}", hasher.finish()));

    // A version that was looked into stays as it is, unless it is in a folder of its own.
    let written = folder.join("doc").join(format!("{name}.json"));
    let read = || fs::read_to_string(&written).ok().and_then(|text| Api::read(&text, known_as));
    if package.id.starts_with("registry+") {
        if let Some(api) = read() {
            return Ok(api);
        }
    }

    // rustc lets only a nightly write this, or whoever asks for it by this name.
    let features = package.features.join(",");
    let chosen = ["--no-default-features", "--features", &features];
    let chosen = if package.is_member { &chosen[..] } else { &[] };

    let asked = cargo()
        .args(["rustdoc", "--quiet", "--lib", "-p", &package.id, "--target-dir"])
        .arg(&folder)
        .args(chosen)
        .args(["--", "-Zunstable-options", "--output-format", "json"])
        .env("RUSTC_BOOTSTRAP", "1")
        .current_dir(project)
        .output();

    let asked = asked.map_err(|why| failed(name, &why.to_string()))?;
    if !asked.status.success() {
        return Err(failed(name, &String::from_utf8_lossy(&asked.stderr)));
    }

    let form = "this rustdoc writes in a form that this version of Carnelian does not know";
    read().ok_or_else(|| failed(name, form))
}
