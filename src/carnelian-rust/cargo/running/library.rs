//! The crate `carnelian-std`, for programs that have no project around them.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io;
use std::path::Path;

use crate::cargo::files::renew;
use crate::cargo::library::Library;

include!(concat!(env!("OUT_DIR"), "/library_files.rs"));

/// All dependencies of the program, including the features of `carnelian-std` that it uses. Only what `is_for_python`
/// has the part for Python.
pub fn dependencies(
    folder: &Path,
    rust: &str,
    needs: &str,
    is_for_python: bool,
) -> io::Result<String> {
    let mut library = Library::default();
    library.add(rust);
    if !is_for_python {
        library.features.remove("python");
    }

    let runtime;
    let needs = if library.runtime {
        runtime = with_runtime(needs);
        &runtime
    } else {
        needs
    };

    if !library.needed {
        return Ok(needs.to_owned());
    }

    // The program may have taken another name from the same crate with `from rust`.
    for line in needs.lines() {
        if line.starts_with("carnelian_std = ") || line.starts_with("carnelian-std = ") {
            let mut both = line.to_owned();
            for feature in &library.features {
                both = both.replacen("features = [", &format!("features = [{feature:?}, "), 1);
            }
            return Ok(needs.replacen(line, &both, 1));
        }
    }

    let line = library.line(&beside(folder)?);
    Ok(format!("{line}\n{needs}"))
}

/// Adds the runtime to an async program, keeping the selected Tokio version.
fn with_runtime(needs: &str) -> String {
    if let Some(line) = needs.lines().find(|line| line.starts_with("tokio = ")) {
        let both = line.replacen("features = [", "features = [\"rt\", \"time\", \"net\", ", 1);
        return needs.replacen(line, &both, 1);
    }
    format!("{needs}tokio = {{ version = \"1\", features = [\"rt\", \"time\", \"net\"] }}\n")
}

/// The source of the crate, written beside the project when the compiler carries it.
fn beside(folder: &Path) -> io::Result<String> {
    if FILES.is_empty() {
        return Ok(format!("version = \"={}\"", env!("CARGO_PKG_VERSION")));
    }

    // Another compiler may have another one.
    let mut hasher = DefaultHasher::new();
    FILES.hash(&mut hasher);
    let name = format!("carnelian-std-{:016x}", hasher.finish());
    for (path, text) in FILES {
        renew(&folder.with_file_name(&name).join(path), text)?;
    }
    Ok(format!("path = \"../{name}\""))
}
