//! What the Rust of the project itself offers to its `.crn` files.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::{env, fs, io};

use crate::cargo::command::output;
use crate::cargo::crates::cache;
use crate::cargo::crates::metadata::{cargo, own_package, OwnPackage};
use crate::cargo::crates::platform::Platform;
use crate::cargo::files::below;
use crate::cargo::stand_ins::{has_trait, stand_in};
use crate::imports::Api;
use crate::source::SourceFile;
use crate::syntax::tree::OWN;

/// Set while the project is looked into. `carnelian::build` writes only names then.
pub const LOOKS: &str = "CARNELIAN_LOOKS";

/// What rustc says when an `impl` has more than the stand-in of its trait.
const TRAIT_OF_STAND_IN: [&str; 3] = ["E0049", "E0185", "E0195"];

/// What stands before a message about the Rust of the project.
const WRONG: &str = "cannot look into the Rust of this project";

/// Everything in the project in `folder` that one of its files can use.
pub fn api(folder: &Path, platform: &Platform) -> Result<Api, String> {
    // The Rust is being looked into just now, for a file that cannot be known before it.
    if env::var_os(LOOKS).is_some() {
        return Err(WRONG.to_owned());
    }

    let failed = |why: &str| format!("{WRONG}: {}", why.trim());
    let package = own_package(folder).map_err(|why| failed(&why))?;
    let text = written(folder, &package, platform).map_err(|why| failed(&why))?;

    let form = "this rustdoc writes in a form that this version of Carnelian does not know";
    Api::read_own(&text, OWN).ok_or_else(|| failed(form))
}

/// What rustdoc writes about the project. It is asked again only when something changed that it reads.
fn written(folder: &Path, package: &OwnPackage, platform: &Platform) -> Result<String, String> {
    let say = |why: io::Error| why.to_string();
    let features = features(package);
    let state = state_of(folder, &features).map_err(say)?;

    let mut hasher = DefaultHasher::new();
    (&package.id, platform).hash(&mut hasher);
    let place = cache().join(format!("own-{}-{:016x}", package.target, hasher.finish()));
    let seen = place.join("seen");

    let mut asked = cargo();
    asked.args(["rustdoc", "--quiet", "-p", &package.id]);
    let doc = platform.docs(&mut asked, &place);
    let doc = doc.join(format!("{}.json", package.target.replace('-', "_")));
    if fs::read_to_string(&seen).is_ok_and(|text| text == state) {
        if let Ok(text) = fs::read_to_string(&doc) {
            return Ok(text);
        }
    }

    match package.is_library {
        true => asked.arg("--lib"),
        false => asked.args(["--bin", &package.target]),
    };
    if let Some(features) = features {
        asked.args(["--no-default-features", "--features", &features.join(",")]);
    }

    // rustc lets only a nightly write this, or whoever asks for it by this name.
    let form = ["--output-format", "json", "--document-private-items"];
    let asked = asked.args(["--", "-Zunstable-options"]).args(form);
    let asked = asked.env("RUSTC_BOOTSTRAP", "1").env(LOOKS, "1").current_dir(folder);
    let asked = output(asked).map_err(say)?;
    if !asked.status.success() {
        return Err(first_error(&String::from_utf8_lossy(&asked.stderr)));
    }

    let text = fs::read_to_string(&doc).map_err(say)?;
    fs::write(&seen, state).map_err(say)?;
    Ok(text)
}

/// The first mistake that rustc found, with its place, in one line.
fn first_error(said: &str) -> String {
    let mut lines = said.lines().skip_while(|line| !line.starts_with("error"));
    let Some(error) = lines.next() else {
        return said.to_owned();
    };

    let what = error.split_once(": ").map_or(error, |(_, what)| what);
    let place = lines.next().and_then(|line| line.trim().strip_prefix("--> "));
    let hint = match TRAIT_OF_STAND_IN.iter().any(|code| error.contains(code)) {
        true => "; a trait that Rust implements stands in a `.crn` file that takes nothing from `rust.crate`",
        false => "",
    };
    match place {
        Some(place) => format!("{what} ({}){hint}", place.replace('\\', "/")),
        None => format!("{what}{hint}"),
    }
}

/// The features that this build has. Nothing outside of a build, where those of the project count.
fn features(package: &OwnPackage) -> Option<Vec<String>> {
    env::var_os("OUT_DIR")?;
    let is_on = |name: &&String| {
        let name = name.to_uppercase().replace('-', "_");
        env::var_os(format!("CARGO_FEATURE_{name}")).is_some()
    };
    Some(package.features.iter().filter(is_on).cloned().collect())
}

/// A text that is another one as soon as rustdoc could say something else: the Rust, and the names in the
/// `.crn` files. What is in a function of these does not count.
fn state_of(folder: &Path, features: &Option<Vec<String>>) -> io::Result<String> {
    let mut hasher = DefaultHasher::new();
    (crate::VERSION, features).hash(&mut hasher);
    for path in [folder.join("Cargo.toml"), folder.join("Cargo.lock")] {
        fs::read(path).unwrap_or_default().hash(&mut hasher);
    }

    for path in below(folder, "rs")? {
        (path.display().to_string(), fs::read(&path)?).hash(&mut hasher);
    }
    for path in below(folder, "crn")? {
        let name = path.display().to_string();
        let file = SourceFile::new(name.clone(), &fs::read_to_string(&path)?);
        (name, stand_in(&file), has_trait(&file).then_some(&file.text)).hash(&mut hasher);
    }
    Ok(format!("{:016x}", hasher.finish()))
}
