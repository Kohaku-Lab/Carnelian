//! Capitalizing the first character of a text.

/// A text with its first character uppercased and all following characters lowercased.
pub fn capitalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();

    if let Some(first) = chars.next() {
        let mut upper = first.to_uppercase();
        if let Some(head) = upper.next() {
            out.push(head);
        }
        for rest in upper {
            out.extend(rest.to_lowercase());
        }
    }

    for one in chars {
        out.extend(one.to_lowercase());
    }
    out
}
