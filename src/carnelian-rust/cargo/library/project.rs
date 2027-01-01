//! Repairs for a project that lacks the crate or a feature of it.

use std::env;
use std::path::Path;

use crate::cargo::command::output;
use crate::cargo::crates::{cargo, package, Platform};
use crate::cargo::library::Library;
use crate::imports::Json;

impl Library {
    /// What to add to a project, when cargo can show that it is missing even with all features.
    pub fn missing(&self, project: &Path) -> Option<String> {
        if self.runtime {
            let tokio = package(project, "tokio").ok()?;
            if tokio.is_none_or(|one| !one.features.iter().any(|f| f == "rt")) {
                return Some(
                    "async main needs Tokio: cargo add tokio --features rt,time,net".to_owned(),
                );
            }
        }
        if !self.needed {
            return None;
        }

        let manifest = project.join("Cargo.toml").canonicalize().ok()?;
        let said = metadata(project, "--no-deps")?;
        let packages = said.get("packages").items();
        let own = packages.iter().find(|one| {
            Path::new(one.get("manifest_path").text()).canonicalize().as_ref().ok()
                == Some(&manifest)
        })?;
        let Json::List(deps) = own.get("dependencies") else { return None };

        for dep in deps {
            let Json::Text(name) = dep.get("name") else { return None };
            if dep.get("kind").text() == "build" {
                continue;
            }
            if name == "carnelian-std" {
                if self.features.is_empty() || dep.get("optional").is_true() {
                    return None;
                }
                return self.repair(&metadata(project, "--all-features")?);
            }

            if name == "carnelian_std"
                || dep.get("rename").text().replace('-', "_") == "carnelian_std"
            {
                return None;
            }
        }

        let line = self.line(&format!("git = {:?}", env!("CARGO_PKG_REPOSITORY")));
        Some(format!("add this under [dependencies] in Cargo.toml:\n{line}"))
    }

    /// The features to add when a single dependency is missing some.
    pub(super) fn repair(&self, said: &Json) -> Option<String> {
        let resolve = said.get("resolve");
        let Json::Text(root) = resolve.get("root") else { return None };
        let nodes = resolve.get("nodes").items();
        let node = |id: &str| nodes.iter().find(|one| one.get("id").text() == id);
        let Json::List(deps) = node(root)?.get("deps") else { return None };
        let packages = said.get("packages").items();

        let mut present = None;
        for dep in deps {
            let Json::Text(id) = dep.get("pkg") else { return None };
            let package = packages.iter().find(|one| one.get("id").text() == id)?;
            let Json::Text(name) = package.get("name") else { return None };
            if name != "carnelian-std" {
                continue;
            }
            if present.is_some() {
                return None;
            }
            present = Some(node(id)?);
        }

        let Json::List(features) = present?.get("features") else { return None };
        let mut enabled = self.features.clone();
        for feature in features {
            let Json::Text(feature) = feature else { return None };
            enabled.insert(feature.clone());
        }
        if enabled.len() == features.len() {
            return None;
        }
        let features = enabled.into_iter().collect::<Vec<_>>();
        Some(format!("in Cargo.toml, give `carnelian-std` these features: features = {features:?}"))
    }
}

/// Whether a manifest always brings `carnelian-std` along for the program itself.
pub fn is_listed(manifest: &str) -> bool {
    let mut section = "";
    manifest.lines().map(str::trim).any(|line| {
        if line.starts_with('[') {
            section = line;
        }
        let is_it =
            line.split(['=', '.']).next().is_some_and(|name| name.trim() == "carnelian-std");
        section == "[dependencies]" && is_it && !line.contains("optional")
    })
}

/// What cargo can tell without changing the lock file or fetching anything.
fn metadata(project: &Path, scope: &str) -> Option<Json> {
    let mut command = cargo();
    command.args(["metadata", "--format-version", "1", "--frozen", scope]);

    // The packages of other systems need not be on this machine. Cargo tells a build script its target.
    let target = match env::var_os("OUT_DIR") {
        Some(_) => env::var("TARGET").ok(),
        None => Platform::of(project, None).ok().map(|one| one.triple),
    };
    if let Some(target) = target {
        command.args(["--filter-platform", &target]);
    }
    let asked = output(command.current_dir(project)).ok()?;
    if !asked.status.success() {
        return None;
    }

    Json::read(&String::from_utf8(asked.stdout).ok()?)
}
