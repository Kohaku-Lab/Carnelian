//! Swapping letter case in a text.

/// Uppercases lowercase characters and lowercases uppercase characters.
pub fn swapcase(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for one in text.chars() {
        if one.is_uppercase() {
            out.extend(one.to_lowercase());
        } else if one.is_lowercase() {
            out.extend(one.to_uppercase());
        } else {
            out.push(one);
        }
    }
    out
}
