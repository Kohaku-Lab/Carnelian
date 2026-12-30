//! Which helpers a file calls, now that its lines are written.

use std::collections::{BTreeMap, BTreeSet};

use crate::form::rust::Helper;

/// Those of `all` that the text of a file names, those in `asked`, and what these name in turn. One that
/// only adds a trait to other types has no name, and stays.
pub fn used(
    all: &BTreeSet<Helper>,
    asked: &BTreeSet<Helper>,
    text: &str,
    source: impl Fn(Helper) -> &'static str,
) -> BTreeSet<Helper> {
    let is_named = |helper: Helper| {
        let names = names(source(helper));
        names.is_empty() || names.iter().any(|name| says(text, "crn::", name))
    };
    let mut found: BTreeSet<Helper> =
        all.iter().copied().filter(|one| asked.contains(one) || is_named(*one)).collect();

    let codes: BTreeMap<Helper, String> =
        all.iter().map(|one| (*one, code(source(*one)))).collect();

    loop {
        let more: Vec<Helper> = all
            .difference(&found)
            .copied()
            .filter(|other| {
                let names = names(source(*other));
                found.iter().any(|one| {
                    one.needs().contains(other)
                        || names.iter().any(|name| says(&codes[one], "", name))
                })
            })
            .collect();

        if more.is_empty() {
            return found;
        }
        found.extend(more);
    }
}

/// The code of a helper, without its comments and without what its texts say.
fn code(source: &str) -> String {
    let lines = source.lines().filter(|line| !line.trim_start().starts_with("//"));
    let code = lines.collect::<Vec<_>>().join("\n");

    // A quote that stands for itself begins no text.
    let code = code.replace("\\\\", "").replace("\\\"", "").replace("'\"'", "");
    code.split('"').step_by(2).collect::<Vec<_>>().join("\"\"")
}

/// The names that a helper has for others.
fn names(source: &str) -> Vec<&str> {
    let words = ["fn ", "struct ", "enum ", "trait ", "type ", "const "];
    let is_part = |one: char| one.is_alphanumeric() || one == '_';

    let lines = source.lines().filter_map(|line| line.strip_prefix("pub "));
    let names = lines.filter_map(|line| words.iter().find_map(|word| line.strip_prefix(word)));
    names.filter_map(|rest| rest.split(|one| !is_part(one)).next()).collect()
}

/// Whether a name stands in a text after `before`, and not as a part of another one.
pub fn says(text: &str, before: &str, name: &str) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let whole = format!("{before}{name}");

    text.match_indices(&whole).any(|(at, _)| {
        !text[..at].ends_with(|c| is_word(c) || c == ':')
            && !(name.ends_with(is_word) && text[at + whole.len()..].starts_with(is_word))
    })
}
