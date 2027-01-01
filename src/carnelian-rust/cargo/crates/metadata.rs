//! Which version of a crate a project uses, as cargo says it.

use std::env;
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

use crate::cargo::crates::platform::Platform;
use crate::cargo::crates::queries::metadata;
use crate::imports::Json;

/// A crate in the version that a project uses.
pub struct Package {
    /// The id that cargo knows it by.
    pub id: String,
    /// The name of its library, as `use` says it.
    pub library: String,
    name: String,
    version: String,
    /// Its folder, when it comes from nowhere else.
    folder: Option<String>,
    pub features: Vec<String>,
    /// Whether it is one of the workspace, for which cargo has to be told the features.
    pub is_member: bool,
}

impl Package {
    /// The line of a `Cargo.toml` that asks for this very crate under a name.
    pub fn need(&self, name: &str) -> String {
        let from = match &self.folder {
            Some(folder) => format!("path = {folder:?}"),
            None => format!("version = \"={}\"", self.version),
        };
        format!(
            "{name} = {{ package = {:?}, {from}, default-features = false, features = {:?} }}",
            self.name, self.features
        )
    }
}

/// Cargo for a question whose answer is read here: without what the environment says about the build around this one,
/// and without colors.
pub fn cargo() -> Command {
    let mut cargo = Command::new(env::var_os("CARGO").unwrap_or(OsString::from("cargo")));
    let not_ours = [
        "CARGO_BUILD_RUSTFLAGS",
        "CARGO_BUILD_TARGET",
        "CARGO_ENCODED_RUSTDOCFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_MAKEFLAGS",
        "CARGO_TARGET_DIR",
        "MAKEFLAGS",
        "RUSTDOCFLAGS",
        "RUSTFLAGS",
    ];

    not_ours.iter().for_each(|name| {
        cargo.env_remove(name);
    });
    cargo.env("CARGO_TERM_COLOR", "never");
    cargo
}

/// The crate that the project in `folder` calls `name`, if it uses one. Otherwise what cargo says.
pub fn package(folder: &Path, name: &str) -> Result<Option<Package>, String> {
    package_of(folder, None, name, &Platform::of(folder, None)?)
}

/// The same for a name that the crate with the id `user` uses, or the project where that is not given.
pub fn package_of(
    folder: &Path,
    user: Option<&str>,
    name: &str,
    platform: &Platform,
) -> Result<Option<Package>, String> {
    let said = metadata(folder, Some(&platform.triple))?;
    Ok(find(&said, user, name))
}

/// The crate that a package calls `name`, in what cargo says.
fn find(said: &Json, user: Option<&str>, name: &str) -> Option<Package> {
    let resolve = said.get("resolve");
    let nodes = resolve.get("nodes").items();
    let node = |id: &str| nodes.iter().find(|node| node.get("id").text() == id);

    // What only a test or a `build.rs` needs is not there for the program.
    let root = node(user.unwrap_or(resolve.get("root").text()))?;
    let is_there = |one: &&Json| {
        let kinds = one.get("dep_kinds").items();
        one.get("name").text() == name && kinds.iter().any(|kind| *kind.get("kind") == Json::Null)
    };
    let id = root.get("deps").items().iter().find(is_there)?.get("pkg").text();

    let mut packages = said.get("packages").items().iter();
    let package = packages.find(|one| one.get("id").text() == id)?;
    let is_registry = package.get("source").text().starts_with("registry+");
    let manifest = Path::new(package.get("manifest_path").text());
    let folder = manifest.parent().map(|folder| folder.display().to_string());

    // What it is called, and what of it is there.
    let mut targets = package.get("targets").items().iter();
    let is_library = |one: &&Json| {
        one.get("kind").items().iter().any(|kind| !["bin", "custom-build"].contains(&kind.text()))
    };
    let library = targets.find(is_library)?.get("name").text();
    let features = node(id)?.get("features").items().iter();

    let mut members = said.get("workspace_members").items().iter();
    Some(Package {
        is_member: members.any(|one| one.text() == id),
        id: id.to_owned(),
        library: library.replace('-', "_"),
        name: package.get("name").text().to_owned(),
        version: package.get("version").text().to_owned(),
        folder: folder.filter(|_| !is_registry),
        features: features.map(|one| one.text().to_owned()).collect(),
    })
}

/// The package of a project, as cargo has to be asked about it.
pub struct OwnPackage {
    pub id: String,
    /// The name of what is built: its library, or else its first program.
    pub target: String,
    pub is_library: bool,
    /// All features that it has, whether they are on or not.
    pub features: Vec<String>,
}

/// The import name of a runtime dependency, preferring an exact match over a renamed package.
pub fn declared_as(folder: &Path, name: &str) -> Result<Option<String>, String> {
    let said = metadata(folder, None)?;
    let package = member(&said, folder)?;
    let dependencies = package.get("dependencies").items();
    let mut renamed = None;
    for one in dependencies.iter().filter(|one| *one.get("kind") == Json::Null) {
        let original = one.get("name").text();
        let alias = one.get("rename").text();
        let key = if alias.is_empty() { original } else { alias }.replace('-', "_");
        if key == name {
            return Ok(Some(key));
        }

        if original.replace('-', "_") == name {
            renamed = Some(key);
        }
    }
    Ok(renamed)
}

/// The package whose manifest is in `folder`, among all workspace members.
fn member<'a>(said: &'a Json, folder: &Path) -> Result<&'a Json, String> {
    let manifest = |path: &Path| path.canonicalize().ok();
    let own = manifest(&folder.join("Cargo.toml"));
    let mut packages = said.get("packages").items().iter();
    let package = packages.find(|one| manifest(Path::new(one.get("manifest_path").text())) == own);
    package.ok_or_else(|| "its Cargo.toml has no package".to_owned())
}

/// The package whose `Cargo.toml` is in this folder. Otherwise what cargo says.
pub fn own_package(folder: &Path) -> Result<OwnPackage, String> {
    let said = metadata(folder, None)?;
    let package = member(&said, folder)?;

    // A program that stands beside a library uses that, and its files are in the library.
    let is_kind = |one: &&Json, names: &[&str]| {
        one.get("kind").items().iter().any(|kind| names.contains(&kind.text()))
    };
    let targets = package.get("targets").items();
    let library = targets.iter().find(|one| is_kind(one, &["lib", "rlib", "cdylib", "staticlib"]));
    let target = library.or(targets.iter().find(|one| is_kind(one, &["bin"])));
    let target = target.ok_or("it has neither a library nor a program")?;

    Ok(OwnPackage {
        id: package.get("id").text().to_owned(),
        target: target.get("name").text().to_owned(),
        is_library: library.is_some(),
        features: package.get("features").entries().map(|(name, _)| name.to_owned()).collect(),
    })
}
