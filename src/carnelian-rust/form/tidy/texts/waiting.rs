//! Which values of a line can wait until all of them are worked out.

use std::collections::HashSet;

use crate::form::rust::Expr;

/// Whether those `behind` a value leave all that it names as it is. Nobody can change what has one of the `fixed` names,
/// but somebody may take it.
pub fn stays(value: &Expr, behind: &[Expr], fixed: &HashSet<String>) -> bool {
    let (Some(names), Some(others)) = (names_of([value]), names_of(behind)) else { return false };
    let is_left = |name: &String| {
        !others.contains(name)
            || fixed.contains(name) && !behind.iter().any(|other| takes(other, name))
    };
    names.iter().all(is_left)
}

/// The names in some values, or `None` where one has lines of its own.
fn names_of<'a>(all: impl IntoIterator<Item = &'a Expr>) -> Option<HashSet<String>> {
    let mut names = HashSet::new();
    for one in all {
        match one {
            Expr::Name(text) => words(text, &mut names),
            Expr::Written(parts) => {
                parts.iter().flatten().for_each(|text| words(text, &mut names));
            }
            _ => {}
        }
        names.extend(names_of(one.parts()?)?);
    }
    Some(names)
}

/// The words of a text of Rust that can be variables: no path, no call and no member.
fn words(text: &str, names: &mut HashSet<String>) {
    let is_word = |one: char| one.is_alphanumeric() || one == '_';
    let mut rest = text;

    while let Some(at) = rest.find(is_word) {
        let between = &rest[..at];
        let end = rest[at..].find(|one| !is_word(one)).map_or(rest.len(), |end| at + end);
        let (word, after) = (&rest[at..end], &rest[end..]);

        let is_member = between.ends_with('.');
        let is_other = after.starts_with("::") || after.starts_with('(') || after.starts_with('!');
        if !is_member && !is_other && !between.ends_with("::") {
            names.insert(word.to_owned());
        }
        rest = after;
    }
}

/// Whether a value may take what has this name, and not only look at it.
fn takes(value: &Expr, name: &str) -> bool {
    let is_it = |one: &Expr| matches!(one, Expr::Name(one) if one == name);
    match value {
        value if is_it(value) => true,
        Expr::Borrow(on) | Expr::Field { of: on, .. } if is_it(on) => false,
        Expr::Method { on, args, .. } if is_it(on) => args.iter().any(|arg| takes(arg, name)),

        Expr::Written(parts) => {
            let mut said = HashSet::new();
            parts.iter().flatten().for_each(|text| words(text, &mut said));
            said.contains(name)
                || parts.iter().filter_map(|one| one.as_ref().err()).any(|part| takes(part, name))
        }
        value => value.parts().is_none_or(|parts| parts.into_iter().any(|part| takes(part, name))),
    }
}
