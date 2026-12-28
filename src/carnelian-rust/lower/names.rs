//! Names of a program that mean something else in Rust.

/// Words of Rust that are free in the language, and become names as `r#word`.
const WORDS: [&str; 30] = [
    "abstract", "become", "box", "const", "do", "dyn", "extern", "false", "final", "fn", "gen",
    "impl", "let", "loop", "macro", "mod", "move", "mut", "override", "priv", "pub", "ref",
    "static", "true", "type", "typeof", "unsafe", "unsized", "use", "virtual",
];

/// Words of Rust that cannot become names.
const FIXED: [&str; 6] = ["self", "Self", "super", "crate", "where", "_"];

/// Types that every Rust file knows, and the module of the helpers.
const TYPES: [&str; 8] = ["Box", "Option", "Result", "Self", "Some", "String", "Vec", "crn"];

/// The Rust name for the class `text`.
pub fn type_name(text: &str) -> String {
    if TYPES.contains(&text) {
        format!("{text}_")
    } else {
        name(text)
    }
}

/// The Rust name for `text`.
pub fn name(text: &str) -> String {
    if FIXED.contains(&text) {
        format!("{text}_")
    } else if WORDS.contains(&text) {
        format!("r#{text}")
    } else {
        text.to_owned()
    }
}
