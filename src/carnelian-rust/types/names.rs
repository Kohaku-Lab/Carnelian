//! Names that may have a path before them.

/// The name of something without the path that leads to it.
pub fn short(name: &str) -> &str {
    name.rsplit("::").next().unwrap_or(name)
}

/// The name of something as a message says it: what is in another file has its own name, and what is in
/// a crate has the path to it.
pub fn said(name: &str) -> &str {
    if name.starts_with("super::") {
        short(name)
    } else {
        name
    }
}
