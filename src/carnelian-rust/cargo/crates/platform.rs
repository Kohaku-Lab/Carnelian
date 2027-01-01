//! The platform of a project's imports and rustdoc output.

use std::env;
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
        let target = target_name(folder, requested)?;
        let triple = match target.as_deref() {
            None | Some("host-tuple") => host(folder)?,
            Some(name) => name.to_owned(),
        };
        Ok(Self { triple, explicit: target.is_some() })
    }

    /// The byte width of a native word, including targets selected by a Cargo build script.
    pub fn pointer_bytes(folder: &Path, requested: Option<&str>) -> Result<usize, String> {
        if requested.is_none() {
            if let Ok(bits) = env::var("CARGO_CFG_TARGET_POINTER_WIDTH") {
                return byte_count(&bits);
            }
        }

        let rustc = env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        let mut command = Command::new(rustc);
        command.args(["--print", "cfg"]).current_dir(folder);
        if let Some(target) = target_name(folder, requested)?.filter(|t| t != "host-tuple") {
            command.args(["--target", &target]);
        }
        let reply = command.output().map_err(|why| format!("cannot start `rustc`: {why}"))?;
        if !reply.status.success() {
            return Err(String::from_utf8_lossy(&reply.stderr).trim().to_owned());
        }

        let cfg = String::from_utf8_lossy(&reply.stdout);
        let width = cfg.lines().find_map(|line| line.strip_prefix("target_pointer_width="));
        byte_count(width.ok_or("no target pointer width from rustc")?.trim_matches('"'))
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

/// One compiler target for both crate signatures and primitive byte conversions.
fn target_name(folder: &Path, requested: Option<&str>) -> Result<Option<String>, String> {
    let configured = env::var("CARGO_BUILD_TARGET").ok();
    let requested = requested.or(configured.as_deref());
    let build = if requested.is_none() { settings(folder)? } else { Json::Null };
    let name = match build.get("target") {
        Json::Null => match requested {
            Some(name) => name,
            None => return Ok(None),
        },
        Json::Text(name) => name.as_str(),
        Json::List(items) if items.len() == 1 => items[0].text(),
        _ => return Err("choose one target in Cargo's build.target to check imports".into()),
    };

    if name.ends_with(".json") || name.is_empty() {
        return Err("checking imports needs a built-in Rust target".into());
    }
    if !name.contains('-') || name.contains(['/', '\\', ':']) {
        return Err(format!("not a Rust target triple: {name}"));
    }
    Ok(Some(name.to_owned()))
}

/// Whole bytes in a positive number of bits.
fn byte_count(bits: &str) -> Result<usize, String> {
    let count = bits.parse::<usize>().ok().filter(|n| *n > 0 && n % 8 == 0);
    count.map(|n| n / 8).ok_or_else(|| format!("invalid target pointer width: {bits}"))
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
