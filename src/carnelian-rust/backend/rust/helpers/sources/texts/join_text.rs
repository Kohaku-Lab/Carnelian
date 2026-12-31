//! Text assembled from one walk.

/// Joins each piece to the preceding ones with the separator in between.
pub fn join_text(parts: impl IntoIterator<Item = impl AsRef<str>>, separator: &str) -> String {
    let mut out = String::new();
    for (at, part) in parts.into_iter().enumerate() {
        if at != 0 {
            out.push_str(separator);
        }
        out.push_str(part.as_ref());
    }
    out
}
