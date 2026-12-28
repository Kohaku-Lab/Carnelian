//! Lists, and parts of them.

use crate::syntax::tree::{Comprehension, Expr};
use crate::syntax::writer::values::value::{value, TIGHTEST};

/// `[a, b]`.
pub fn list(items: &[Expr]) -> String {
    let items: Vec<String> = items.iter().map(|one| value(one, 0)).collect();
    format!("[{}]", items.join(", "))
}

/// `[element for name in source if condition]`.
pub fn comprehension(one: &Comprehension) -> String {
    let conditions: String =
        one.conditions.iter().map(|condition| format!(" if {}", value(condition, 2))).collect();
    let (element, source) = (value(&one.element, 0), value(&one.source, 2));

    format!("[{element} for {} in {source}{conditions}]", one.name.text)
}

/// `of[from:to]`.
pub fn slice(of: &Expr, from: Option<&Expr>, to: Option<&Expr>) -> String {
    let end = |one: Option<&Expr>| one.map_or(String::new(), |one| value(one, 0));

    format!("{}[{}:{}]", value(of, TIGHTEST), end(from), end(to))
}
