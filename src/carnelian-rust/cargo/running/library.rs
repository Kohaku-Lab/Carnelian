//! The crate `carnelian-std`, for programs that have no project around them.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io;
use std::path::Path;

use crate::cargo::files::renew;

include!(concat!(env!("OUT_DIR"), "/library_files.rs"));

/// The line of a `Cargo.toml` that asks for the crate. Its files are written beside the `folder` of the
/// project, unless this compiler came without them.
pub fn beside(folder: &Path) -> io::Result<String> {
    if FILES.is_empty() {
        return Ok(format!("carnelian-std = \"={}\"\n", env!("CARGO_PKG_VERSION")));
    }

    // Another compiler may have another one.
    let mut hasher = DefaultHasher::new();
    FILES.hash(&mut hasher);
    let name = format!("carnelian-std-{:016x}", hasher.finish());
    for (path, text) in FILES {
        renew(&folder.with_file_name(&name).join(path), text)?;
    }
    Ok(format!("carnelian-std = {{ path = \"../{name}\" }}\n"))
}
