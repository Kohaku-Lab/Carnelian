//! A small Cargo project around the Rust of some files.

use std::collections::hash_map::DefaultHasher;
use std::fs::File;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, io};

use crate::cargo::command::output;
use crate::cargo::files::renew;
use crate::cargo::messages::{shown, Shown};
use crate::cargo::running::library;
use crate::cargo::running::together::Together;

/// What cargo makes of a project.
#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub enum Makes {
    Program,
    /// A program that is optimized, which takes longer to build.
    Release,
    /// An extension module of Python. It is there to be fast, so it is optimized.
    Extension,
}

impl Makes {
    /// The folder of the target that cargo writes to.
    fn profile(self) -> &'static str {
        match self {
            Self::Program => "debug",
            Self::Release | Self::Extension => "release",
        }
    }
}

/// A project in the folder for things that may be deleted. The same files get the same one again, so
/// that cargo builds only what is new.
pub struct Project {
    pub name: String,
    makes: Makes,
    folder: PathBuf,
}

impl Project {
    /// The project for these files, whose paths begin at the root of the disk.
    pub fn of(paths: &[PathBuf], makes: Makes, crates: &crate::cargo::Crates) -> Self {
        let mut hasher = DefaultHasher::new();
        (paths, makes, crates.numeric_key()).hash(&mut hasher);
        let kind = if makes == Makes::Extension { "carnelian" } else { "program" };
        let name = format!("{kind}_{:016x}", hasher.finish());

        let folder = env::temp_dir().join("carnelian-run").join(&name);
        Self { name, makes, folder }
    }

    /// A folder beside that of the project.
    pub fn beside(&self, name: &str) -> PathBuf {
        self.folder.with_file_name(name)
    }

    /// Keeps other programs from using the project, until what it gives is dropped.
    pub fn lock(&self) -> io::Result<File> {
        fs::create_dir_all(&self.folder)?;
        let file = File::create(self.folder.join("lock"))?;
        file.lock()?;
        Ok(file)
    }

    /// Under the project lock, move aside only the library whose loading failed. A second
    /// caller may already have replaced it with a good one while this caller was waiting.
    pub fn quarantine(path: &Path, rejected: (u64, u128)) -> io::Result<()> {
        let file = match fs::metadata(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            other => other?,
        };
        let modified = file.modified()?.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        if rejected == (file.len(), modified.as_nanos()) {
            fs::rename(path, path.with_extension("bad"))?;
        }
        Ok(())
    }

    /// Writes the files of the project: the Rust of the program, and `around` that calls it. `needs` are the lines about
    /// the crates that it uses. Gives a number that is another one when something in them is.
    pub fn write(&self, all: &Together, around: &str, needs: &str) -> io::Result<u64> {
        let is_for_python = self.makes == Makes::Extension;
        let needs = library::dependencies(&self.folder, &all.text, needs, is_for_python)?;
        let manifest = self.manifest(&needs);
        let first = if self.makes == Makes::Extension { "src/lib.rs" } else { "src/main.rs" };

        // On macOS the names of Python are found when it loads the library.
        let is_loose = self.makes == Makes::Extension && cfg!(target_os = "macos");
        let build = if is_loose { LOOSE } else { "fn main() {}\n" };

        let program = self.folder.join("src/program.rs");
        renew(&self.folder.join("Cargo.toml"), &manifest)?;
        renew(&self.folder.join("build.rs"), build)?;
        renew(&self.folder.join(first), around)?;
        renew(&program, &all.text)?;
        all.map.write(&program)?;
        let tb = all.map.write_traceback(&program, "src/program.rs")?;

        let mut hasher = DefaultHasher::new();
        (crate::VERSION, &manifest, build, around, &all.text, &tb).hash(&mut hasher);
        Ok(hasher.finish())
    }

    /// Builds it for the host, for the Python at this path. Gives the program or the library, or what rustc says and
    /// whether that is about Rust of the user.
    pub fn build(&self, python: &str) -> io::Result<Result<PathBuf, (String, bool)>> {
        self.build_for(python, None)
    }

    /// Builds it for `target`, or for the host when it is absent. The target is normally a WebAssembly target.
    pub fn build_for(
        &self,
        python: &str,
        target: Option<&str>,
    ) -> io::Result<Result<PathBuf, (String, bool)>> {
        let target_dir = self.beside("target");
        let mut cargo = Command::new("cargo");
        cargo.args(["build", "--quiet", "--message-format=json", "--target-dir"]).arg(&target_dir);
        cargo.env("CARGO_TERM_COLOR", "never");

        if let Some(target) = target {
            cargo.args(["--target", target]);
        }

        if self.makes.profile() == "release" {
            cargo.arg("--release");
        }
        if self.makes == Makes::Extension {
            cargo.env("PYO3_PYTHON", python);
        }

        let built = output(cargo.current_dir(&self.folder).env_remove("CARGO_BUILD_TARGET"))?;
        if built.status.success() {
            let made = target_dir.join(target.unwrap_or_default()).join(self.makes.profile());

            return Ok(Ok(match self.makes {
                Makes::Program | Makes::Release => {
                    let suffix = if target.is_some() { ".wasm" } else { env::consts::EXE_SUFFIX };
                    made.join(format!("{}{}", self.name, suffix))
                }
                Makes::Extension => {
                    let (before, after) = (env::consts::DLL_PREFIX, env::consts::DLL_SUFFIX);
                    made.join(format!("{before}{}{after}", self.name))
                }
            }));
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

    /// The `Cargo.toml`, with these lines about crates.
    fn manifest(&self, needs: &str) -> String {
        let (parts, crates) = match self.makes {
            Makes::Program | Makes::Release => (PROGRAM, ""),
            Makes::Extension => (LIBRARY, PYO3),
        };

        format!(
            "\
[package]
name = \"{}\"
version = \"0.0.0\"
edition = \"2021\"

[workspace]
{parts}
[dependencies]
{crates}{needs}
[profile.dev]
debug = 'line-tables-only'

[profile.release]
debug = 'line-tables-only'
",
            self.name
        )
    }
}

/// What a program has there. A file may have a part for Python, which is left out.
const PROGRAM: &str = "
[features]
python = []
";
/// What a library for Python has in its `Cargo.toml`.
const LIBRARY: &str = "
[lib]
crate-type = [\"cdylib\"]

[features]
default = [\"python\"]
python = []
";
/// The crate that makes one.
const PYO3: &str =
    "pyo3 = { version = \"0.30\", features = [\"extension-module\", \"abi3-py311\"] }\n";
/// A `build.rs` that lets names open.
const LOOSE: &str = concat!(
    "fn main() {\n",
    "    println!(\"cargo:rustc-cdylib-link-arg=-undefined\");\n",
    "    println!(\"cargo:rustc-cdylib-link-arg=dynamic_lookup\");\n",
    "}\n",
);
