//! The platform of a project's imports and rustdoc output.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cargo::command::output;
use crate::cargo::crates::metadata::cargo;
use crate::imports::Json;

/// One Cargo build target. An explicit target has its own output directory.
#[derive(Clone, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Platform {
    pub triple: String,
    explicit: bool,
}

impl Platform {
    /// The target selected by Cargo in this source directory.
    pub fn of(folder: &Path, requested: Option<&str>) -> Result<Self, String> {
        let build = if requested.is_none() { settings(folder)? } else { Json::Null };
        let target = match build.get("target") {
            Json::Null => requested,
            Json::Text(name) => Some(name.as_str()),
            Json::List(items) if items.len() == 1 => Some(items[0].text()),
            _ => return Err("choose one target in Cargo's build.target to check imports".into()),
        };

        let triple = match target {
            Some(name) if name.ends_with(".json") || name.is_empty() => {
                return Err("checking imports needs a built-in Rust target".into());
            }
            None | Some("host-tuple") => host(folder)?,
            Some(name) => name.to_owned(),
        };
        if !triple.contains('-') || triple.contains(['/', '\\', ':']) {
            return Err(format!("not a Rust target triple: {triple}"));
        }
        Ok(Self { triple, explicit: target.is_some() })
    }

    /// The command and directory for the same target as the dependency graph.
    pub fn docs(&self, command: &mut Command, folder: &Path) -> PathBuf {
        command.arg("--target-dir").arg(folder);
        if self.explicit {
            command.arg("--target").arg(&self.triple);
            folder.join(&self.triple).join("doc")
        } else {
            folder.join("doc")
        }
    }
}

/// The merged build settings, including parent directories and Cargo home.
fn settings(folder: &Path) -> Result<Json, String> {
    let mut command = cargo();
    command.args(["-Zunstable-options", "config", "get", "build", "--format", "json-value"]);
    command.env("RUSTC_BOOTSTRAP", "1").current_dir(folder);
    let reply = output(&mut command).map_err(|why| why.to_string())?;

    if !reply.status.success() {
        let why = String::from_utf8_lossy(&reply.stderr);
        if why.lines().any(|line| line == "error: config value `build` is not set") {
            return Ok(Json::Null);
        }
        return Err(why.into_owned());
    }
    Json::read(&String::from_utf8_lossy(&reply.stdout))
        .ok_or_else(|| "invalid Cargo settings".into())
}

/// The host of the Rust compiler in the project.
fn host(folder: &Path) -> Result<String, String> {
    let mut command = cargo();
    command.args(["-Zunstable-options", "rustc", "--print", "host-tuple"]);
    command.env("RUSTC_BOOTSTRAP", "1").current_dir(folder);
    let reply = output(&mut command).map_err(|why| why.to_string())?;

    if !reply.status.success() {
        return Err(String::from_utf8_lossy(&reply.stderr).into_owned());
    }
    Ok(String::from_utf8_lossy(&reply.stdout).trim().to_owned())
}
