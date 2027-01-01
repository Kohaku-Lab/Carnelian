//! Lists and dicts, and parts of them.

use crate::syntax::tree::{Comprehension, DictComprehension, Each, Expr, Pattern};
use crate::syntax::writer::values::value::{value, TIGHTEST};

/// `[a, b]`.
pub fn list(items: &[Expr]) -> String {
    format!("[{}]", with_commas(items))
}

/// A list with `*items` or a dict with `**entries` among ordinary values.
pub fn expanded(dict: bool, parts: &[(bool, Expr)]) -> String {
    let (open, star, close) = if dict { ("{", "**", "}") } else { ("[", "*", "]") };
    let parts = parts.iter().map(|(spread, part)| {
        let text = value(part, 0);
        if *spread {
            format!("{star}{text}")
        } else {
            text[1..text.len() - 1].to_owned()
        }
    });
    format!("{open}{}{close}", parts.collect::<Vec<_>>().join(", "))
}

/// `a, b`.
pub fn with_commas(items: &[Expr]) -> String {
    items.iter().map(|one| value(one, 0)).collect::<Vec<String>>().join(", ")
}

/// `{key: value}`.
pub fn dict(entries: &[(Expr, Expr)]) -> String {
    let entries: Vec<String> =
        entries.iter().map(|(key, one)| format!("{}: {}", value(key, 0), value(one, 0))).collect();
    format!("{{{}}}", entries.join(", "))
}

/// `element for target in source if condition`, without its brackets.
pub fn comprehension(one: &Comprehension) -> String {
    let modifier = if one.together { " together" } else { "" };
    format!("{}{modifier} {}", value(&one.element, 0), each(&one.each))
}

/// `{key: value for target in source if condition}`.
pub fn dict_comprehension(one: &DictComprehension) -> String {
    format!("{{{}: {} {}}}", value(&one.key, 0), value(&one.value, 0), each(&one.each))
}

/// `for target in source if condition`.
fn each(one: &Each) -> String {
    let conditions: String =
        one.conditions.iter().map(|condition| format!(" if {}", value(condition, 2))).collect();

    let next = one.next.as_ref().map_or(String::new(), |inner| format!(" {}", each(inner)));
    format!("for {} in {}{conditions}{next}", pattern(&one.target), value(&one.source, 2))
}

/// The names behind `for`.
pub fn pattern(one: &Pattern) -> String {
    let parts = match one {
        Pattern::Name(name) => return name.text.clone(),
        Pattern::Place(place) => return value(place, 0),
        Pattern::Rest(part) => return format!("*{}", pattern(part)),
        Pattern::Several(parts) => parts,
    };

    let parts: Vec<String> = parts
        .iter()
        .map(|part| match part {
            Pattern::Several(_) => format!("({})", pattern(part)),
            _ => pattern(part),
        })
        .collect();
    let comma = if parts.len() == 1 { "," } else { "" };
    format!("{}{comma}", parts.join(", "))
}

/// `of[from:to]` or `of[from:to:step]`.
pub fn slice(of: &Expr, from: Option<&Expr>, to: Option<&Expr>, step: Option<&Expr>) -> String {
    let end = |one: Option<&Expr>| one.map_or(String::new(), |one| value(one, 0));

    match step {
        Some(step) => {
            format!("{}[{}:{}:{}]", value(of, TIGHTEST), end(from), end(to), value(step, 0))
        }
        None => format!("{}[{}:{}]", value(of, TIGHTEST), end(from), end(to)),
    }
}
