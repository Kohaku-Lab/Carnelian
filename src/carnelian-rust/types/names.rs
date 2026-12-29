//! Names that may have a path before them.

use crate::stdlib::ROOT;

/// Whether the name belongs to another Carnelian file.
pub fn in_file(name: &str) -> bool {
    matches!(name.split_once("::"), Some(("super" | ROOT, _)))
}

/// The name of something without the path that leads to it.
pub fn short(name: &str) -> &str {
    name.rsplit("::").next().unwrap_or(name)
}

/// The name of something as a message says it: what is in another file has its own name, and what is in
/// a crate has the path to it.
pub fn said(name: &str) -> &str {
    if in_file(name) {
        short(name)
    } else {
        name
    }
}
