//! A small Cargo project around the Rust of one file.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, io};

/// A project in the folder for things that may be deleted. The same file gets the same one again, so
/// that cargo builds only what is new.
pub struct Project {
    folder: PathBuf,
    name: String,
}

impl Project {
    /// The project for the file at `path`, with its Rust and the `main.rs` around that.
    pub fn new(path: &str, rust: &str, main: &str) -> io::Result<Self> {
        let mut hasher = DefaultHasher::new();
        fs::canonicalize(path)?.hash(&mut hasher);
        let name = format!("program_{:016x}", hasher.finish());

        let folder = env::temp_dir().join("carnelian-run").join(&name);
        fs::create_dir_all(folder.join("src"))?;
        renew(&folder.join("Cargo.toml"), &manifest(&name, rust))?;
        renew(&folder.join("src/program.rs"), rust)?;
        renew(&folder.join("src/main.rs"), main)?;

        Ok(Self { folder, name })
    }

    /// Builds it, and gives the program or what cargo said.
    pub fn build(&self) -> io::Result<Result<PathBuf, String>> {
        let target = self.folder.with_file_name("target");
        let built = Command::new("cargo")
            .args(["build", "--quiet", "--target-dir"])
            .arg(&target)
            .current_dir(&self.folder)
            .env_remove("CARGO_BUILD_TARGET")
            .output()?;

        if !built.status.success() {
            return Ok(Err(String::from_utf8_lossy(&built.stderr).into_owned()));
        }
        let program = format!("{}{}", self.name, env::consts::EXE_SUFFIX);
        Ok(Ok(target.join("debug").join(program)))
    }
}

/// The `Cargo.toml` of a project.
fn manifest(name: &str, rust: &str) -> String {
    let needs = if rust.contains("indexmap::") { "indexmap = \"2\"\n" } else { "" };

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

/// Writes a file, unless it says that already. Cargo builds again what is newer than before.
fn renew(path: &Path, text: &str) -> io::Result<()> {
    match fs::read_to_string(path) {
        Ok(there) if there == text => Ok(()),
        _ => fs::write(path, text),
    }
}
