//! What `crn::Shared` is in a file, and what goes with it.
//!
//! A file for one thread has it written out. One for Python takes it from `carnelian-std`, which has it
//! for all threads when the crate is built with the feature `python`.

use std::collections::BTreeSet;

use crate::form::rust::{Helper, Pointers};

/// Each name with its Rust for one thread, and the names that this uses.
const NAMES: [(&str, &str, &[&str]); 4] = [
    ("Shared", include_str!("sources/pointers/shared_type.rs"), &[]),
    ("shared", include_str!("sources/pointers/shared.rs"), &["Shared"]),
    ("alone", include_str!("sources/pointers/alone.rs"), &["Shared"]),
    ("place", include_str!("sources/pointers/place.rs"), &["Shared"]),
];

/// The Rust of a helper that is about pointers, in a file that does not spell them out.
pub fn source(helper: Helper) -> Option<&'static str> {
    Some(match helper {
        Helper::TakeShared => include_str!("sources/pointers/take_shared.rs"),
        Helper::ReprRound => include_str!("sources/pointers/round.rs"),
        Helper::ReprShared => include_str!("sources/pointers/repr.rs"),
        Helper::ShownShared => include_str!("sources/pointers/shown.rs"),
        _ => return None,
    })
}

/// The same for the pointers to what has things right in it.
fn own_source(helper: Helper) -> Option<&'static str> {
    Some(match helper {
        Helper::ReprRound => include_str!("sources/pointers/own/round.rs"),
        Helper::ReprShared => include_str!("sources/pointers/own/repr.rs"),
        Helper::ShownShared => include_str!("sources/pointers/own/shown.rs"),
        _ => return None,
    })
}

/// The definitions of the names that a file uses, or its helpers. `text` is the file up to them.
pub fn definitions(pointers: Pointers, text: &str, helpers: &BTreeSet<Helper>) -> Vec<String> {
    if pointers == Pointers::Spelled {
        return Vec::new();
    }

    // Others have functions of their own with such names. A local variable may have one, too, so only a
    // call or a type counts.
    let for_wholes = helpers.iter().filter_map(|one| own_source(*one)).map(without_head);
    let helpers: Vec<&str> = helpers.iter().filter_map(|one| source(*one)).collect();
    let is_in_helper = |name: &str| {
        let is_it = |end| helpers.iter().any(|one| uses(one, "", &format!("{name}{end}")));
        is_it("(") || is_it("<")
    };
    let of_things = needed(|name| uses(text, "crn::", name) || is_in_helper(name));
    let of_wholes = needed(|name| uses(text, "crn::own::", name));

    if pointers == Pointers::Plain {
        let mut all: Vec<_> = of_things.iter().map(|(_, source)| without_head(source)).collect();
        if !of_wholes.is_empty() {
            all.push("pub use carnelian_std::own::plain as own;\n".to_owned());
            all.extend(for_wholes);
        }
        return all;
    }

    let mut all = Vec::new();
    if !of_things.is_empty() {
        let names: Vec<&str> = of_things.iter().map(|(name, _)| *name).collect();
        all.push(either("carnelian_std::shared", &format!("::{{{}}}", names.join(", "))));
    }
    if !of_wholes.is_empty() {
        all.push(either("carnelian_std::own", " as own"));
        all.extend(for_wholes);
    }
    all
}

/// Takes names from the module for Python, or from the one that stands in for it.
fn either(module: &str, names: &str) -> String {
    format!(
        "#[cfg(feature = \"python\")]
pub use {module}::python{names};
#[cfg(not(feature = \"python\"))]
pub use {module}::plain{names};
"
    )
}

/// The names that something uses, and those that these use.
fn needed(is_used: impl Fn(&str) -> bool) -> Vec<(&'static str, &'static str)> {
    let used: Vec<_> = NAMES.iter().filter(|(name, ..)| is_used(name)).collect();
    let is_there = |name| used.iter().any(|(one, _, needs)| *one == name || needs.contains(&name));
    NAMES
        .iter()
        .filter(|(name, ..)| is_there(*name))
        .map(|(name, source, _)| (*name, *source))
        .collect()
}

/// Whether a name stands in a text after `before`, and not as a part of another one.
fn uses(text: &str, before: &str, name: &str) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let whole = format!("{before}{name}");
    text.match_indices(&whole).any(|(at, _)| {
        !text[..at].ends_with(|c| is_word(c) || c == ':')
            && !(name.ends_with(is_word) && text[at + whole.len()..].starts_with(is_word))
    })
}

/// The Rust without the line that says what the file is for.
fn without_head(source: &str) -> String {
    source.lines().skip(2).map(|line| format!("{line}\n")).collect()
}
