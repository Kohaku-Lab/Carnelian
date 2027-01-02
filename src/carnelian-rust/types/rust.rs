//! Rust identifier rules shared across checking, lowering, and module layout.

use std::collections::HashSet;

use crate::stdlib::ROOT;
use crate::types::short;

/// What kind of Rust item a user name stands for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RustKind {
    Type,
    TypeParam,
    Variant,
    Function,
    Method,
    Field,
    Local,
    Module,
    Const,
}

/// Words of Rust that become names as `r#word`.
const WORDS: [&str; 48] = [
    "as", "async", "await", "break", "continue", "else", "enum", "for", "if", "in", "match",
    "return", "struct", "trait", "try", "while", "yield", "abstract", "become", "box", "const",
    "do", "dyn", "extern", "false", "final", "fn", "gen", "impl", "let", "loop", "macro", "mod",
    "move", "mut", "override", "priv", "pub", "ref", "static", "true", "type", "typeof", "unsafe",
    "unsized", "use", "virtual", "where",
];

/// Words of Rust that cannot become raw identifiers.
const FIXED: [&str; 5] = ["self", "Self", "super", "crate", "_"];

/// Prelude constructors emitted bare in Rust, avoided except behind an enum path.
const BARE: [&str; 3] = ["Some", "Ok", "Err"];

/// Rust 2021 prelude types and traits, primitives, standard crates, and compiler modules.
const TYPES: [&str; 58] = [
    "AsMut",
    "AsRef",
    "Box",
    "Clone",
    "Copy",
    "Default",
    "DoubleEndedIterator",
    "Drop",
    "Eq",
    "ExactSizeIterator",
    "Extend",
    "Fn",
    "FnMut",
    "FnOnce",
    "From",
    "FromIterator",
    "Into",
    "IntoIterator",
    "Iterator",
    "Option",
    "Ord",
    "PartialEq",
    "PartialOrd",
    "Result",
    "Self",
    "Send",
    "Sized",
    "String",
    "Sync",
    "ToOwned",
    "ToString",
    "TryFrom",
    "TryInto",
    "Unpin",
    "Vec",
    "alloc",
    "bool",
    "char",
    "core",
    "crn",
    "f32",
    "f64",
    "i8",
    "i16",
    "i32",
    "i64",
    "i128",
    "isize",
    "python",
    ROOT,
    "std",
    "str",
    "u8",
    "u16",
    "u32",
    "u64",
    "u128",
    "usize",
];

/// Inherent methods that every generated struct or error already has.
const METHODS: [&str; 3] = ["because", "clone", "new"];

/// Whether `text` cannot be a raw identifier in Rust and must be renamed with `_`.
pub fn is_fixed(text: &str) -> bool {
    FIXED.contains(&text) || BARE.contains(&text)
}

/// The base Rust identifier for `text` of `kind`.
pub fn rust_ident(text: &str, kind: RustKind) -> String {
    match kind {
        RustKind::Type | RustKind::TypeParam if TYPES.contains(&text) => format!("{text}_"),
        RustKind::Variant => bare_ident(text),
        RustKind::Method if METHODS.contains(&text) => format!("{text}_"),
        RustKind::Const => ident(&text.to_uppercase()),
        _ => ident(text),
    }
}

/// The Rust identifier reserved by the shared handle of a class.
pub fn reference(name: &str) -> String {
    rust_ident(&format!("{name}Ref"), RustKind::Type)
}

/// The error type of a function or a producer, qualified by its class for a method.
pub fn error_name(function: &str, class: Option<&str>) -> String {
    let mut name = class.map(short).unwrap_or_default().to_owned();
    for part in function.split('_') {
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            name.extend(first.to_uppercase());
            name.push_str(chars.as_str());
        }
    }
    name.push_str("Error");
    name
}

/// The Rust identifier for `text` of `kind`, appending `_` until not present in `taken`.
pub fn choose(text: &str, kind: RustKind, taken: &HashSet<String>) -> String {
    let mut out = rust_ident(text, kind);
    while taken.contains(&out) {
        if let Some(word) = out.strip_prefix("r#") {
            out = format!("{word}_");
        } else {
            out.push('_');
        }
    }
    out
}

/// Escapes user module segments in a relative (`super::...`) or standard (`__crn_std::...`) prefix.
pub fn module_path(before: &str) -> String {
    if !before.starts_with("super") && !before.starts_with(ROOT) {
        return before.to_owned();
    }

    let mut leading = true;
    let parts = before.split("::").map(|part| {
        if leading && (part == "super" || part == ROOT) {
            return part.to_owned();
        }
        leading = false;
        rust_ident(part, RustKind::Module)
    });
    parts.collect::<Vec<_>>().join("::")
}

/// Whether a name of a variable, function or module is not one as Rust writes them: it has a capital letter, or two `_`
/// inside.
pub fn has_upper(text: &str) -> bool {
    let bare = bare(text);
    bare.chars().any(char::is_uppercase) || bare.trim_matches('_').contains("__")
}

/// Whether a name of a type, trait or variant is not one as Rust writes them: it begins with a small letter, or has `_`
/// inside.
pub fn is_lower_type(text: &str) -> bool {
    let bare = bare(text).trim_matches('_');
    bare.contains('_') || bare.chars().next().is_some_and(|first| !first.is_uppercase())
}

/// A name without the mark that lets it be a word of Rust.
fn bare(text: &str) -> &str {
    text.strip_prefix("r#").unwrap_or(text)
}

/// A name of a variable, function or module as Rust writes them: `run_a` for `run_A`.
pub fn snake_name(text: &str) -> String {
    let words = bare(text).split('_').filter(|word| !word.is_empty());
    words.map(str::to_lowercase).collect::<Vec<_>>().join("_")
}

/// A name of a type as Rust writes them: `BadOne` for `bad_one`.
pub fn camel_name(text: &str) -> String {
    let words = bare(text).split('_').map(|word| {
        let mut letters = word.chars();
        let first = letters.next().into_iter().flat_map(char::to_uppercase);
        first.chain(letters).collect::<String>()
    });
    words.collect()
}

/// What stands above a function, or before a module, with these names of its own.
pub fn allow_names<'a>(names: impl IntoIterator<Item = &'a str>) -> &'static str {
    if names.into_iter().any(has_upper) {
        "#[allow(non_snake_case)]\n"
    } else {
        ""
    }
}

/// What stands above a type with this name.
pub fn allow_type(name: &str) -> &'static str {
    if is_lower_type(name) {
        "#[allow(non_camel_case_types)]\n"
    } else {
        ""
    }
}

/// `pub mod name`, which says so where the name is not one as Rust writes them.
pub fn module_item(name: &str) -> String {
    format!("{}pub mod {name}", allow_names([name]).replace('\n', " "))
}

/// `impl<T: Clone> what`, which says so where a type parameter is not named as Rust writes them. Every `impl` of a type
/// with parameters begins here.
pub fn implementing(generics: &str, what: &str) -> String {
    let allow = if has_lower_param(generics) { "#[allow(non_camel_case_types)]\n" } else { "" };
    format!("{allow}impl{generics} {what}")
}

/// Whether one of the parameters in `<T, K: Clone>` is not named as Rust writes them.
pub fn has_lower_param(generics: &str) -> bool {
    let Some(inner) = generics.strip_prefix('<').and_then(|rest| rest.strip_suffix('>')) else {
        return false;
    };

    let mut deep = 0;
    let parts = inner.split(|letter: char| {
        match letter {
            '<' | '(' | '[' => deep += 1,
            '>' | ')' | ']' => deep -= 1,
            _ => {}
        }
        letter == ',' && deep == 0
    });
    let names = parts.map(|part| part.split(':').next().unwrap_or(part).trim());
    names.filter(|name| !name.starts_with('\'')).any(is_lower_type)
}

/// The method that copies any value with the trait `name`: `apart_any_gate` for `AnyGate`.
pub fn copy_name(name: &str) -> String {
    let mut text = String::from("apart");
    let last = name.rsplit_once("::").map_or(name, |(_, last)| last);
    for letter in last.trim_start_matches('_').chars() {
        if letter.is_uppercase() {
            text.push('_');
        }
        text.extend(letter.to_lowercase());
    }
    text
}

/// Escapes a Rust keyword or fixed word, avoiding bare prelude constructors.
fn ident(text: &str) -> String {
    if BARE.contains(&text) {
        format!("{text}_")
    } else {
        bare_ident(text)
    }
}

/// Escapes only Rust keywords and fixed words, for positions always qualified by a type path.
fn bare_ident(text: &str) -> String {
    if FIXED.contains(&text) {
        format!("{text}_")
    } else if WORDS.contains(&text) {
        format!("r#{text}")
    } else {
        text.to_owned()
    }
}
