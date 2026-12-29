//! Lists and dicts, and parts of them.

use crate::syntax::tree::{Comprehension, DictComprehension, Each, Expr, Pattern};
use crate::syntax::writer::values::value::{value, TIGHTEST};

/// `[a, b]`.
pub fn list(items: &[Expr]) -> String {
    format!("[{}]", with_commas(items))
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
    format!("{} {}", value(&one.element, 0), each(&one.each))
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
        Pattern::Several(parts) => parts,
    };

    let parts: Vec<String> = parts
        .iter()
        .map(|part| match part {
            Pattern::Name(name) => name.text.clone(),
            Pattern::Several(_) => format!("({})", pattern(part)),
        })
        .collect();
    parts.join(", ")
}

/// `of[from:to]`.
pub fn slice(of: &Expr, from: Option<&Expr>, to: Option<&Expr>) -> String {
    let end = |one: Option<&Expr>| one.map_or(String::new(), |one| value(one, 0));

    format!("{}[{}:{}]", value(of, TIGHTEST), end(from), end(to))
}
