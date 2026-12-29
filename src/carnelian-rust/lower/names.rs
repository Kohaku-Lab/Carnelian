//! Names of a program that mean something else in Rust.

use crate::check::rust_name;
use crate::stdlib::ROOT;

/// Words of Rust that become names as `r#word`. Those that are words of the language, too, name only files.
const WORDS: [&str; 48] = [
    "as", "async", "await", "break", "continue", "else", "enum", "for", "if", "in", "match",
    "return", "struct", "trait", "try", "while", "yield", "abstract", "become", "box", "const",
    "do", "dyn", "extern", "false", "final", "fn", "gen", "impl", "let", "loop", "macro", "mod",
    "move", "mut", "override", "priv", "pub", "ref", "static", "true", "type", "typeof", "unsafe",
    "unsized", "use", "virtual", "where",
];

/// Words of Rust that cannot become names.
const FIXED: [&str; 5] = ["self", "Self", "super", "crate", "_"];

/// Variants that every Rust file knows without their enum.
const BARE: [&str; 3] = ["Some", "Ok", "Err"];

/// Types that every Rust file knows, and the modules that the compiler adds.
const TYPES: [&str; 9] =
    ["Box", "Option", "Result", "Self", "String", "Vec", "crn", "python", ROOT];

/// Methods that every struct has.
const METHODS: [&str; 3] = ["because", "clone", "new"];

/// The Rust name for the class `text`.
pub fn type_name(text: &str) -> String {
    path(text, |text| match TYPES.contains(&text) {
        true => format!("{text}_"),
        false => name(text),
    })
}

/// The Rust name for the variant `text`, which always stands behind its enum.
pub fn variant_name(text: &str) -> String {
    if BARE.contains(&text) {
        text.to_owned()
    } else {
        name(text)
    }
}

/// The Rust name for something that may be in another file: `last` says how the last part is called.
pub fn path(text: &str, last: impl Fn(&str) -> String) -> String {
    match text.rsplit_once("::") {
        Some((before, text)) => format!("{before}::{}", last(text)),
        None => last(text),
    }
}

/// The Rust name for the method `text`.
pub fn method_name(text: &str) -> String {
    let special = rust_name(text);
    if special != text {
        special.to_owned()
    } else if METHODS.contains(&text) {
        format!("{text}_")
    } else {
        name(text)
    }
}

/// The method that copies any value with the trait `name`: `boxed_any_gate` for `AnyGate`.
pub fn copy_name(name: &str) -> String {
    let mut text = String::from("boxed");
    let last = name.rsplit_once("::").map_or(name, |(_, last)| last);
    for letter in last.trim_start_matches('_').chars() {
        if letter.is_uppercase() {
            text.push('_');
        }
        text.extend(letter.to_lowercase());
    }
    text
}

/// The Rust name for a variable. What the compiler named itself has a dot in its name.
pub fn own_name(text: &str) -> String {
    name(text.rsplit_once('.').map_or(text, |(_, last)| last))
}

/// The Rust name for a constant, which has capital letters there.
pub fn const_name(text: &str) -> String {
    name(&text.to_uppercase())
}

/// The Rust name for `text`.
pub fn name(text: &str) -> String {
    if FIXED.contains(&text) || BARE.contains(&text) {
        format!("{text}_")
    } else if WORDS.contains(&text) {
        format!("r#{text}")
    } else {
        text.to_owned()
    }
}

/// Whether a Rust identifier contains an uppercase ASCII letter.
pub fn has_upper(text: &str) -> bool {
    text.trim_start_matches("r#").bytes().any(|byte| byte.is_ascii_uppercase())
}
