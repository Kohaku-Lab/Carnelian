//! Whether a value can stand where its name is used.

use std::collections::HashMap;

use crate::form::inline::keeping::lets_hold;
use crate::form::inline::moving::Moves;
use crate::form::inline::places::says_type;
use crate::form::inline::values::does::{does_when, holds, is_function, may_stop_when, Does, When};
use crate::form::inline::values::finding::find;
use crate::form::inline::values::said::count_value;
use crate::form::inline::values::taking::{changes_any, gives_away, names_in};
use crate::form::rust::{Expr, Helper, Stmt, StmtKind};

/// Types of which the text shows nothing but numbers and texts, and runs nothing.
const PLAIN: [&str; 7] = ["Option", "String", "Vec", "bool", "f64", "i64", "str"];

/// What it does to make the text of something plain that has a name in these lines. A list that others have, too, is
/// looked into.
pub fn plain_text(value: &Expr, lines: &[Stmt]) -> Option<Does> {
    let Expr::Help { helper: Helper::Repr, args } = value else { return None };
    let shown = match args.as_slice() {
        [Expr::Name(name)] => name,
        [Expr::Borrow(of)] => match &**of {
            Expr::Name(name) => name,
            _ => return None,
        },
        _ => return None,
    };

    let ty = lines.iter().rev().find_map(|line| match &line.kind {
        StmtKind::Let { name, ty, .. } if name == shown => ty.as_ref(),
        _ => None,
    })?;
    let own = ty.replace("crn::Shared", "");
    let mut words = own.split(|one: char| !one.is_alphanumeric()).filter(|word| !word.is_empty());
    let is_plain = words.all(|word| PLAIN.contains(&word));
    let is_shared = own != *ty || ty.starts_with('&');
    is_plain.then_some(if is_shared { Does::Looks } else { Does::Names })
}

/// Whether a value can stand where a line uses its name. `shows` knows what texts do of which nobody hears that they
/// are made.
pub fn fits(
    line: &StmtKind,
    (name, value): (&str, &Expr),
    shows: &dyn Fn(&Expr) -> Option<Does>,
    how: &Moves,
) -> bool {
    let mut before = Vec::new();
    let all = line.values();
    let Some(at) = all.iter().position(|one| find(one, name, &mut before)) else { return false };

    // What a loop goes through stays as it is, also when a name in it gets another value.
    if let StmtKind::For { body, .. } = line {
        if gets_another(body, value) {
            return false;
        }
    }

    // A value that nobody says the type of has to get it from the line, and so does a function, which has a
    // type of its own.
    let asks = asks_for_type(value) || is_function(value);
    if asks && !says_type(line, name, how.plain.program) {
        return false;
    }

    let does = does_when(value, how.when);
    if does == Does::Nothing {
        return true;
    }

    is_ready(&before, value, shows, how)
        && (is_borrowed_place(value) || !outlives(line, name))
        && (!holds(value) || lets_hold(line, all[at], (name, value), how.when))
}

/// Whether a value can be worked out after these, as if it still came first.
fn is_ready(
    before: &[&Expr],
    value: &Expr,
    shows: &dyn Fn(&Expr) -> Option<Does>,
    how: &Moves,
) -> bool {
    let does = does_when(value, how.when);
    let is_heard = does == Does::Acts || may_stop_when(value, how.when);
    let named = names_in(value);

    before.iter().all(|one| {
        let shown = shows(one);
        match shown.unwrap_or_else(|| does_when(one, how.when)) {
            _ if how.when == When::Late && is_apart(one, &named) => true,
            // Whatever would stop later may not stop first.
            _ if is_heard && shown.is_none() && may_stop_when(one, how.when) => false,
            // What went away there is not here any more.
            _ if gives_away(one, value) => false,

            Does::Nothing => true,
            Does::Names => !changes_any(value, one),
            Does::Looks => does <= Does::Names,
            Does::Acts => false,
        }
    })
}

/// Whether a line only takes something here to change it, which none of these names is.
fn is_apart(value: &Expr, named: &HashMap<String, usize>) -> bool {
    let Expr::BorrowMut(of) = value else { return false };
    let of = match &**of {
        Expr::Deref(of) => of,
        of => of,
    };
    matches!(of, Expr::Name(name) if !named.contains_key(name))
}

/// Whether one of these lines gives another value to a variable that is named in `value`.
fn gets_another(lines: &[Stmt], value: &Expr) -> bool {
    let mut names = HashMap::new();
    count_value(value, &mut names);

    // What stands in the lines of a value counts, too.
    let text = format!("{lines:?}");
    names.keys().any(|name| text.contains(&format!("Assign {{ place: Name({name:?})")))
}

/// Whether a line leaves a name for something that may be inside of what only this line would have.
fn outlives(line: &StmtKind, name: &str) -> bool {
    let is_kept = match line {
        StmtKind::Let { ty, .. } => ty.as_ref().is_none_or(|ty| ty.contains('&')),
        StmtKind::Match { takes, .. } => takes.is_some(),
        StmtKind::LetSome { .. } | StmtKind::LetList { .. } => true,
        _ => false,
    };
    is_kept && line.values().into_iter().any(|value| is_lent(value, name))
}

/// Whether a value is a reference to a variable or to a field of one, which stay where they are.
fn is_borrowed_place(value: &Expr) -> bool {
    matches!(value, Expr::Borrow(place) if place.is_simple())
}

/// Whether a value only borrows what has this name.
fn is_lent(value: &Expr, name: &str) -> bool {
    let is_it = |one: &Expr| find(one, name, &mut Vec::new());
    match value {
        Expr::Borrow(one) | Expr::BorrowMut(one) => is_it(one),
        Expr::Method { on, .. } if is_it(on) => true,
        Expr::Written(_) => is_it(value),
        _ => value.parts().into_iter().flatten().any(|part| is_lent(part, name)),
    }
}

/// Whether a value says no type: it is empty, or could be collected into anything.
fn asks_for_type(value: &Expr) -> bool {
    match value {
        Expr::Method { name, .. } => name.starts_with("collect"),
        Expr::Try(one) => asks_for_type(one),
        Expr::NoItems | Expr::NoEntries | Expr::NoMembers => true,
        Expr::Name(name) => name == "None",
        _ => false,
    }
}
