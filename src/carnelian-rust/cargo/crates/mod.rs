//! What the crates offer that a file takes names from, and what other files do.

mod docs;
mod metadata;
mod modules;
mod numbers;
mod own;
mod platform;
mod queries;

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

pub(super) use metadata::{cargo, package};
pub(super) use platform::Platform;

use crate::cargo::crates::metadata::Package;
use crate::cargo::files::publish;
use crate::cargo::near::Files;
use crate::check::Exports;
use crate::diagnostics::Diagnostic;
use crate::imports::{Apis, Missing, PointerBytes};
use crate::source::SourceFile;
use crate::syntax;
use crate::syntax::tree::{Import, OWN};
use crate::types::Numbers;

pub use own::LOOKS;

/// The crates that were looked into, for the files of one project.
pub struct Crates {
    /// The folder with the `Cargo.toml` that says which version of each crate is used.
    project: Option<PathBuf>,
    platform: OnceCell<Result<Platform, String>>,
    pointer_bytes: OnceCell<PointerBytes>,
    settings: OnceCell<Result<numbers::Settings, Diagnostic>>,
    /// The project diagnostic that also explains why Cargo cannot resolve imports.
    pub(crate) blocked: Option<String>,
    options: Numbers,
    requested: Option<String>,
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
        let strict = project.is_some_and(|folder| builds(folder, &file));
        Self::new(project.map(Path::to_owned), strict, PathBuf::new())
    }

    /// The crates of the project in a folder.
    pub fn of(project: &Path) -> Self {
        Self::new(Some(project.to_owned()), true, project.to_owned())
    }

    /// A translated Python function has no enclosing Cargo project or project defaults.
    pub(super) fn python() -> Self {
        use crate::types::{Floats, Integers};
        let numbers = Numbers { int: Some(Integers::Big), float: Some(Floats::F64) };
        Self::new(None, false, PathBuf::new()).with_numbers(numbers)
    }

    /// No crate so far.
    fn new(project: Option<PathBuf>, is_strict: bool, root: PathBuf) -> Self {
        let (apis, needs, files) = (Apis::new(), BTreeMap::new(), Files::below(root));
        Self {
            project,
            is_strict,
            apis,
            needs,
            own: None,
            files,
            platform: OnceCell::new(),
            pointer_bytes: OnceCell::new(),

            settings: OnceCell::new(),
            blocked: None,
            options: Numbers::default(),
            requested: None,
        }
    }

    /// What was found.
    pub fn apis(&self) -> &Apis {
        &self.apis
    }

    /// The lines that a `Cargo.toml` needs for them.
    pub fn needs(&self) -> String {
        self.needs.values().map(|line| format!("{line}\n")).collect()
    }

    /// The Cargo project whose build script includes this file, if any.
    pub(crate) fn source_project(&self) -> Option<&Path> {
        self.project.as_deref().filter(|_| self.is_strict)
    }

    /// Whether a file took something from the Rust of the project.
    pub fn used_project(&self) -> bool {
        self.own.is_some()
    }

    /// How to run a file that imports the project's Rust.
    pub(crate) fn run_hint(&self) -> &'static str {
        if self.is_strict {
            "this file imports the project's Rust; run the project with `cargo run`"
        } else {
            ONLY_THERE
        }
    }

    /// The data types in the Rust of the project itself, or why nobody knows them.
    pub fn own_types(&mut self) -> Result<Exports, String> {
        if let Some(own) = &self.own {
            return own.clone();
        }

        let api = match &self.project {
            Some(folder) => self.platform(folder).and_then(|target| own::api(folder, &target)),
            None => Err("this file is in no project, so there is no `crate`".to_owned()),
        };
        let own = api.as_ref().map(Exports::of_rust).map_err(Clone::clone);
        self.apis.insert(OWN.to_owned(), api.map_err(|message| Missing { message, repair: None }));
        self.own = Some(own.clone());
        own
    }

    /// An explicit target for this compilation, including standalone imports.
    pub(crate) fn for_target(mut self, target: Option<&str>) -> Self {
        self.requested = target.map(str::to_owned);
        self.pointer_bytes.take();
        self.platform.take();
        self
    }

    /// One lazy query for all the files that use a native word as bytes.
    pub(crate) fn pointer_bytes(&self) -> PointerBytes {
        self.pointer_bytes
            .get_or_init(|| {
                let folder = self.project.clone().unwrap_or_else(|| PathBuf::from("."));
                let target = self.requested.clone();
                PointerBytes::new(move || Platform::pointer_bytes(&folder, target.as_deref()))
            })
            .clone()
    }

    /// The platform of the project for this check.
    fn platform(&self, folder: &Path) -> Result<Platform, String> {
        self.platform.get_or_init(|| Platform::of(folder, self.requested.as_deref())).clone()
    }

    /// Looks into a crate, unless that was done.
    pub fn look_into(&mut self, name: &str) {
        if self.apis.contains_key(name) || ["alloc", "core", "std"].contains(&name) {
            return;
        }

        let found = self.find(name).and_then(|(package, project, target)| {
            self.needs.insert(name.to_owned(), package.need(name));
            docs::api(package, &project, name, &target)
        });
        self.apis.insert(name.to_owned(), found);
    }

    /// The crate that a project means by a name, and the folder of the project.
    fn find(&self, name: &str) -> Result<(Package, PathBuf, Platform), Missing> {
        if let Some(message) = &self.blocked {
            return Err(Missing { message: message.clone(), repair: None });
        }
        if let Some(folder) = &self.project {
            let error = |why: String| failed(name, &why);

            match metadata::declared_as(folder, name) {
                Ok(Some(key)) if key == name => {
                    let target = self.platform(folder).map_err(error)?;
                    let package =
                        metadata::package_of(folder, None, name, &target).map_err(error)?;
                    let package = package.ok_or_else(|| failed(name, "cargo did not enable it"))?;
                    return Ok((package, folder.clone(), target));
                }

                Ok(key) if self.is_strict => return Err(not_listed(name, key)),
                Err(why) if self.is_strict => return Err(error(why)),
                _ => {}
            }
        }

        // The newest one.
        let folder = loose(name).map_err(|why| failed(name, &why.to_string()))?;
        let target =
            Platform::of(&folder, self.requested.as_deref()).map_err(|why| failed(name, &why))?;
        match metadata::package_of(&folder, None, name, &target) {
            Ok(Some(package)) => Ok((package, folder, target)),
            Ok(None) => Err(failed(name, "cargo does not know it")),
            Err(why) => Err(failed(name, &why)),
        }
    }
}

/// What to say about a crate that a project does not have, or has under another name.
fn not_listed(name: &str, key: Option<String>) -> Missing {
    let (message, repair) = match key {
        Some(key) => (
            format!("this project calls the crate `{name}` `{key}`"),
            ("use that name", format!("from rust.{key} import ...")),
        ),
        None => (
            format!("this project does not use the crate `{name}`"),
            ("add it", format!("cargo add {name}")),
        ),
    };
    Missing { message, repair: Some(repair) }
}

/// Whether the build script includes this file in the Cargo project.
fn builds(folder: &Path, file: &Path) -> bool {
    let Ok(script) = fs::read_to_string(folder.join("build.rs")) else { return false };
    let code: String = script.lines().map(|s| s.split("//").next().unwrap()).collect();
    let mut calls = code.split("carnelian::build").skip(1);
    calls.any(|call| {
        let Some(arg) = call.trim_start().strip_prefix('(') else { return false };
        let Some((name, tail)) = arg.trim_start().strip_prefix('"').and_then(|s| s.split_once('"'))
        else {
            return true;
        };
        !tail.trim_start().starts_with(')') || file.starts_with(folder.join(name))
    })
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

    for (file, text) in [("src/lib.rs", ""), ("Cargo.toml", &manifest)] {
        let path = folder.join(file);
        if !fs::read_to_string(&path).is_ok_and(|there| there == text) {
            publish(&path, text)?;
        }
    }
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
    let why = match why.find("\nerror") {
        Some(at) if !why.starts_with("error") => &why[at + 1..],
        _ => why,
    };
    let message = format!("could not check the crate `{name}`: {}", why.trim());
    Missing { message, repair: None }
}
