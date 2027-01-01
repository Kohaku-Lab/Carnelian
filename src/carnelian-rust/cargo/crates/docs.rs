//! What rustdoc says about a crate.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::Path;

use crate::cargo::command::output;
use crate::cargo::crates::metadata::{cargo, package_of, Package};
use crate::cargo::crates::platform::Platform;
use crate::cargo::crates::{cache, failed};
use crate::cargo::files::publish;
use crate::imports::{Api, Missing};

/// What a crate offers. The project in `project` uses it, and calls it `known_as`.
pub fn api(
    package: Package,
    project: &Path,
    known_as: &str,
    platform: &Platform,
) -> Result<Api, Missing> {
    let name = package.library.clone();
    let (mut texts, mut open) = (Vec::new(), vec![package]);

    let mut seen = HashSet::new();
    while let Some(one) = open.pop() {
        if !seen.insert(one.id.clone()) {
            continue;
        }

        let text = written(&one, project, platform)?;
        for part in Api::re_exports(&text) {
            let next = package_of(project, Some(&one.id), &part, platform);
            open.extend(next.map_err(|why| failed(&part, &why))?);
        }
        texts.push(text);
    }

    let form = "this rustdoc writes in a form that this version of Carnelian does not know";
    Api::read(&texts, known_as).ok_or_else(|| failed(&name, form))
}

/// What rustdoc writes about a crate.
fn written(package: &Package, project: &Path, platform: &Platform) -> Result<String, Missing> {
    let name = &package.library;
    let mut hasher = DefaultHasher::new();
    let hidden = name == "clap" && package.features.iter().any(|feature| feature == "derive");
    let private = "--document-private-items";
    (&package.id, &package.features, crate::VERSION, private, platform).hash(&mut hasher);
    if hidden {
        "--document-hidden-items".hash(&mut hasher);
    }
    let folder = cache().join(format!("{name}-{:016x}", hasher.finish()));

    // A version that was looked into stays as it is, unless it is in a folder of its own.
    let mut command = cargo();
    command.args(["rustdoc", "--quiet", "--lib", "-p", &package.id]);
    let made = platform.docs(&mut command, &folder).join(format!("{name}.json"));
    let kept = folder.join(format!("{name}.json"));
    if package.id.starts_with("registry+") {
        if let Ok(text) = fs::read_to_string(&kept) {
            return Ok(text);
        }
    }

    // rustc lets only a nightly write this, or whoever asks for it by this name.
    let features = package.features.join(",");
    let chosen = ["--no-default-features", "--features", &features];
    let chosen = if package.is_member { &chosen[..] } else { &[] };

    let asked = command
        .args(chosen)
        .args(["--", private, "-Zunstable-options", "--output-format", "json"])
        .args(hidden.then_some("--document-hidden-items"))
        .env("RUSTC_BOOTSTRAP", "1")
        .current_dir(project);

    let asked = output(asked).map_err(|why| failed(name, &why.to_string()))?;
    if !asked.status.success() {
        return Err(failed(name, &String::from_utf8_lossy(&asked.stderr)));
    }

    let text =
        fs::read_to_string(made).map_err(|_| failed(name, "rustdoc wrote nothing about it"))?;
    publish(&kept, &text).map_err(|why| failed(name, &why.to_string()))?;
    Ok(text)
}
