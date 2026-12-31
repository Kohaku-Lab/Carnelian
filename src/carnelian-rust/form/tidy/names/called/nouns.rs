//! One and several of a thing.

/// Endings behind which several of a thing have `es`.
const HISSES: [&str; 5] = ["s", "x", "z", "ch", "sh"];

/// Names that fit everything.
const LITTLE: [&str; 9] =
    ["self", "this", "other", "value", "item", "one", "result", "left", "right"];

/// What several things are called of which one has this name.
pub fn several(one: &str) -> String {
    if single(one).is_some() {
        return one.to_owned();
    }

    let is_consonant = |letter: char| !"aeiou".contains(letter);
    match one.strip_suffix('y') {
        Some(stem) if stem.ends_with(is_consonant) => format!("{stem}ies"),
        _ if HISSES.iter().any(|end| one.ends_with(end)) => format!("{one}es"),
        _ => format!("{one}s"),
    }
}

/// What one of several things with this name is called, if the name says that they are several.
pub fn single(several: &str) -> Option<String> {
    if let Some(stem) = several.strip_suffix("ies") {
        return (stem.len() > 1).then(|| format!("{stem}y"));
    }

    if let Some(stem) = several.strip_suffix("es") {
        if ["ss", "x", "ch", "sh"].iter().any(|end| stem.ends_with(end)) {
            return Some(stem.to_owned());
        }
    }

    let stem = several.strip_suffix('s')?;
    let is_one = ["s", "u", "i"].iter().any(|end| stem.ends_with(end));
    (!is_one && stem.len() > 1).then(|| stem.to_owned())
}

/// `UserCard` as `user_card`.
pub fn small(name: &str) -> String {
    let mut out = String::new();
    for letter in name.chars() {
        if letter.is_uppercase() && !out.is_empty() && !out.ends_with('_') {
            let is_word = !name.chars().all(|one| !one.is_lowercase());
            out.push_str(if is_word { "_" } else { "" });
        }
        out.extend(letter.to_lowercase());
    }
    out
}

/// Whether this says something about a thing that has it for a name.
pub fn says_much(name: &str) -> bool {
    let is_word = name.chars().all(|one| one.is_alphanumeric() || one == '_');
    let is_small = name.starts_with(|one: char| one.is_lowercase());
    is_word && is_small && name.len() > 1 && !LITTLE.contains(&name)
}

/// The last part of a field, as `width` in `gate.width`, if that says something.
pub fn word(field: &str) -> Option<String> {
    let last = field.rsplit('.').next().unwrap_or(field);
    let last = last.strip_prefix("r#").unwrap_or(last);
    says_much(last).then(|| last.to_owned())
}
