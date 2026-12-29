//! What the crates offer that a file takes names from, and what other files do.

mod docs;
mod metadata;
mod own;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

pub(super) use metadata::{cargo, package};

use crate::cargo::crates::metadata::Package;
use crate::cargo::files::renew;
use crate::cargo::near::Files;
use crate::check::Exports;
use crate::imports::{Apis, Missing};
use crate::source::SourceFile;
use crate::syntax;
use crate::syntax::tree::{Import, OWN};

pub use own::LOOKS;

/// The crates that were looked into, for the files of one project.
pub struct Crates {
    /// The folder with the `Cargo.toml` that says which version of each crate is used.
    project: Option<PathBuf>,
    /// Whether a crate that this does not name is missing. Otherwise the newest one is taken.
    is_strict: bool,
    apis: Apis,
    /// A line for the `Cargo.toml` of a program that uses each crate.
    needs: BTreeMap<String, String>,
    /// The data types in the Rust of the project itself, once somebody asked for them.
    own: Option<Result<Exports, String>>,
    /// The other files of the program that were looked into.
    pub files: Files,
}

impl Crates {
    /// The crates for a file that may be part of a project.
    pub fn near(file: &str) -> Self {
        let file = env::current_dir().unwrap_or_default().join(file);
        let mut folders = file.ancestors().skip(1);
        let project = folders.find(|folder| folder.join("Cargo.toml").is_file());
        Self::new(project.map(Path::to_owned), false, PathBuf::new())
    }

    /// The crates of the project in a folder.
    pub fn of(project: &Path) -> Self {
        Self::new(Some(project.to_owned()), true, project.to_owned())
    }

    /// No crate so far.
    fn new(project: Option<PathBuf>, is_strict: bool, root: PathBuf) -> Self {
        let (apis, needs, files) = (Apis::new(), BTreeMap::new(), Files::below(root));
        Self { project, is_strict, apis, needs, own: None, files }
    }

    /// What was found.
    pub fn apis(&self) -> &Apis {
        &self.apis
    }

    /// The lines that a `Cargo.toml` needs for them.
    pub fn needs(&self) -> String {
        self.needs.values().map(|line| format!("{line}\n")).collect()
    }

    /// Whether a file took something from the Rust of the project.
    pub fn used_project(&self) -> bool {
        self.own.is_some()
    }

    /// The data types in the Rust of the project itself, or why nobody knows them.
    pub fn own_types(&mut self) -> Result<Exports, String> {
        if let Some(own) = &self.own {
            return own.clone();
        }

        let api = match &self.project {
            Some(folder) => own::api(folder),
            None => Err("this file is in no project, so there is no `crate`".to_owned()),
        };
        let own = api.as_ref().map(Exports::of_rust).map_err(Clone::clone);
        self.apis.insert(OWN.to_owned(), api.map_err(|message| Missing { message, repair: None }));
        self.own = Some(own.clone());
        own
    }

    /// Looks into a crate, unless that was done.
    pub fn look_into(&mut self, name: &str) {
        if self.apis.contains_key(name) || ["alloc", "core", "std"].contains(&name) {
            return;
        }

        let found = self.find(name).and_then(|(package, project)| {
            self.needs.insert(name.to_owned(), package.need(name));
            docs::api(package, &project, name)
        });
        self.apis.insert(name.to_owned(), found);
    }

    /// The crate that a project means by a name, and the folder of the project.
    fn find(&self, name: &str) -> Result<(Package, PathBuf), Missing> {
        let own = self.project.as_ref().map(|folder| (package(folder, name), folder.clone()));
        match own {
            Some((Ok(Some(package)), folder)) => return Ok((package, folder)),
            Some((Ok(None), _)) if self.is_strict => {
                let message = format!("this project does not use the crate `{name}`");
                let repair = Some(("add it", format!("cargo add {name}")));
                return Err(Missing { message, repair });
            }
            Some((Err(why), _)) if self.is_strict => return Err(failed(name, &why)),
            _ => {}
        }

        // The newest one.
        let folder = loose(name).map_err(|why| failed(name, &why.to_string()))?;
        match package(&folder, name) {
            Ok(Some(package)) => Ok((package, folder)),
            Ok(None) => Err(failed(name, "cargo does not know it")),
            Err(why) => Err(failed(name, &why)),
        }
    }
}

/// A project that uses nothing but the newest version of a crate. Gives its folder.
fn loose(name: &str) -> io::Result<PathBuf> {
    let folder = cache().join("newest").join(name);
    let features = match name {
        "serde" | "clap" => "\"derive\"",
        "tokio" => "\"full\"",
        "reqwest" => "\"blocking\", \"json\"",
        _ => "",
    };
    let manifest = format!(
        "[package]\nname = \"newest\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
         [workspace]\n\n[dependencies]\n{name} = {{ version = \"*\", features = [{features}] }}\n"
    );

    renew(&folder.join("Cargo.toml"), &manifest)?;
    renew(&folder.join("src/lib.rs"), "")?;
    fs::canonicalize(&folder).map(|_| folder)
}

/// The folder where what was found out about crates stays.
fn cache() -> PathBuf {
    env::temp_dir().join("carnelian-crates")
}

/// Whether a file takes something from the Rust of its project, so that nothing else can build it.
pub fn needs_project(file: &SourceFile) -> bool {
    syntax::parse(file).0.imports.iter().any(Import::is_own)
}

/// What is said to somebody who wants to build such a file alone.
pub const ONLY_THERE: &str =
    "it takes types from the Rust of its project, as `from rust.crate` says, and only the \
                              project can build that: `carnelian::build(\"src\")` in its build.rs";

/// Why a crate could not be looked into.
fn failed(name: &str, why: &str) -> Missing {
    let message = format!("cannot look into the crate `{name}`: {}", why.trim());
    Missing { message, repair: None }
}
