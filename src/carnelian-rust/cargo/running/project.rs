//! A small Cargo project around the Rust of one file.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::process::Command;
use std::{env, fs, io};

use crate::cargo::files::renew;
use crate::cargo::messages::{shown, Shown};
use crate::cargo::running::library;
use crate::cargo::running::together::Together;

/// A project in the folder for things that may be deleted. The same file gets the same one again, so
/// that cargo builds only what is new.
pub struct Project {
    folder: PathBuf,
    name: String,
}

impl Project {
    /// The project for the file at `path`, with the Rust of its program and the `main.rs` around that. `needs` are the
    /// lines about the crates that it uses.
    pub fn new(path: &str, all: &Together, main: &str, needs: &str) -> io::Result<Self> {
        let path = fs::canonicalize(path)?;
        let mut hasher = DefaultHasher::new();
        path.hash(&mut hasher);
        let name = format!("program_{:016x}", hasher.finish());

        let folder = env::temp_dir().join("carnelian-run").join(&name);
        let program = folder.join("src/program.rs");
        let is_used = all.text.contains("carnelian_std::") && !needs.contains("carnelian-std = ");
        let library = if is_used { library::beside(&folder)? } else { String::new() };
        renew(&folder.join("Cargo.toml"), &manifest(&name, &format!("{library}{needs}")))?;
        renew(&program, &all.text)?;
        renew(&folder.join("src/main.rs"), main)?;

        all.map.write(&program)?;
        Ok(Self { folder, name })
    }

    /// Builds it. Gives the program, or what rustc says and whether that is about Rust of the user.
    pub fn build(&self) -> io::Result<Result<PathBuf, (String, bool)>> {
        let target = self.folder.with_file_name("target");
        let built = Command::new("cargo")
            .args(["build", "--quiet", "--message-format=json", "--target-dir"])
            .arg(&target)
            .current_dir(&self.folder)
            .env_remove("CARGO_BUILD_TARGET")
            .output()?;

        if built.status.success() {
            let program = format!("{}{}", self.name, env::consts::EXE_SUFFIX);
            return Ok(Ok(target.join("debug").join(program)));
        }

        // What rustc says, or cargo when that did not come so far.
        let (mut said, mut is_own) = (String::new(), true);
        for line in String::from_utf8_lossy(&built.stdout).lines() {
            if let Shown::Message { text, is_own: own } = shown(line, &self.folder) {
                said += &format!("{text}\n");
                is_own &= own;
            }
        }
        if said.is_empty() {
            (said, is_own) = (String::from_utf8_lossy(&built.stderr).into_owned(), false);
        }
        Ok(Err((said, is_own)))
    }
}

/// The `Cargo.toml` of a project, with these lines about crates.
fn manifest(name: &str, needs: &str) -> String {
    format!(
        "\
[package]
name = \"{name}\"
version = \"0.0.0\"
edition = \"2021\"

[workspace]

[dependencies]
{needs}
[profile.dev]
debug = false
"
    )
}
