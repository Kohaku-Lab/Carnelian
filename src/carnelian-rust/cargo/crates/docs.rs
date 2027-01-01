//! What rustdoc says about a crate.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::fs::{self, File};
use std::hash::{Hash, Hasher};
use std::io::{self, ErrorKind};
use std::path::Path;

use crate::cargo::command::output;
use crate::cargo::crates::metadata::{cargo, package_of, Package};
use crate::cargo::crates::platform::Platform;
use crate::cargo::crates::{cache, failed};
use crate::cargo::files::publish;
use crate::imports::{Api, Missing};

/// Has rustdoc write about what is not public.
const PRIVATE: &str = "--document-private-items";

/// Has rustdoc write about what a crate keeps out of its documentation.
const HIDDEN: &str = "--document-hidden-items";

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
    (&package.id, &package.features, crate::VERSION, PRIVATE, platform).hash(&mut hasher);
    if hidden {
        HIDDEN.hash(&mut hasher);
    }
    let folder = cache().join(format!("{name}-{:016x}", hasher.finish()));

    // A version that was looked into stays as it is, unless it is in a folder of its own.
    let kept = folder.join(format!("{name}.json"));
    let known = || {
        let is_fixed = package.id.starts_with("registry+");
        is_fixed.then(|| fs::read_to_string(&kept).ok()).flatten()
    };
    if let Some(text) = known() {
        return Ok(text);
    }

    // Another process may be at it, and is done once this one has the lock.
    let error = |why: io::Error| failed(name, &why.to_string());
    let _held = lock(&folder).map_err(error)?;
    if let Some(text) = known() {
        return Ok(text);
    }

    let text = asked(package, project, platform, &folder, hidden.then_some(HIDDEN))?;
    publish(&kept, &text).map_err(error)?;
    Ok(text)
}

/// Keeps other processes out of a folder for as long as the file is open.
fn lock(folder: &Path) -> io::Result<File> {
    fs::create_dir_all(folder)?;
    let file = File::create(folder.join("lock"))?;
    match file.lock() {
        Err(why) if why.kind() != ErrorKind::Unsupported => Err(why),
        _ => Ok(file),
    }
}

/// Lets rustdoc write about a crate, and reads that.
fn asked(
    package: &Package,
    project: &Path,
    platform: &Platform,
    folder: &Path,
    hidden: Option<&str>,
) -> Result<String, Missing> {
    let name = &package.library;
    let mut command = cargo();
    command.args(["rustdoc", "--quiet", "--lib", "-p", &package.id]);
    let made = platform.docs(&mut command, folder).join(format!("{name}.json"));

    // rustc lets only a nightly write this, or whoever asks for it by this name.
    let features = package.features.join(",");
    let chosen = ["--no-default-features", "--features", &features];
    let chosen = if package.is_member { &chosen[..] } else { &[] };

    let asked = command
        .args(chosen)
        .args(["--", PRIVATE, "-Zunstable-options", "--output-format", "json"])
        .args(hidden)
        .env("RUSTC_BOOTSTRAP", "1")
        .current_dir(project);

    let asked = output(asked).map_err(|why| failed(name, &why.to_string()))?;
    if !asked.status.success() {
        return Err(failed(name, &String::from_utf8_lossy(&asked.stderr)));
    }
    fs::read_to_string(made).map_err(|_| failed(name, "rustdoc wrote nothing about it"))
}
