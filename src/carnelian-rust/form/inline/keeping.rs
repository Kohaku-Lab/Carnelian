//! What a line may keep open until it is over.

use crate::form::inline::values::does::{changes, itself, opens_to_change, Does, When};
use crate::form::rust::{Expr, Helper, StmtKind};

/// Whether a line may keep open what a value looks into until the line is over.
pub fn lets_hold(line: &StmtKind, whole: &Expr, (name, value): (&str, &Expr), when: When) -> bool {
    // A name cannot get another value while its old one is open.
    if matches!(line, StmtKind::Assign { place: Expr::Name(_), .. }) {
        return matches!(whole, Expr::Name(_)) && is_apart(value) && opens_only_self(value);
    }

    // A pattern in a head keeps open what it looks into for as long as the block runs.
    let is_pattern = |one: &Expr| matches!(one, Expr::IsLet { .. } | Expr::IsSome { .. });
    if line.values().into_iter().any(is_pattern) {
        return false;
    }

    let is_short = matches!(
        line,
        StmtKind::Let { .. }
            | StmtKind::Return(_)
            | StmtKind::Value(_)
            | StmtKind::Assign { .. }
            | StmtKind::If { .. }
            | StmtKind::While { .. }
    );

    // A name for what is looked into needs the thing to stay open.
    let is_reference =
        matches!(value, Expr::Borrow(_) | Expr::Help { helper: Helper::Item | Helper::Entry, .. });
    let limit = if changes(value) { Does::Names } else { Does::Looks };
    let others = line.values();
    let quiet = others.iter().all(|one| without(one, name, when) <= limit);
    is_short && !(is_reference && matches!(whole, Expr::Name(_))) && quiet
}

/// Whether a value is a thing of its own, whatever it was made from.
fn is_apart(value: &Expr) -> bool {
    match value {
        Expr::Call { function, args } => function == "Some" && args.iter().all(is_apart),
        Expr::Method { name, args, .. } => {
            args.is_empty() && matches!(name.as_str(), "clone" | "collect" | "to_owned" | "to_vec")
        }
        _ => false,
    }
}

/// Whether nothing is open at the end of a value but `self`, which belongs to the caller and so leads into no
/// variable here.
fn opens_only_self(value: &Expr) -> bool {
    match value {
        // What a function opens it closes itself.
        Expr::Closure { .. } => true,
        Expr::Method { on, name, .. } if name.starts_with("borrow") => {
            name == "borrow" && matches!(&**on, Expr::Name(name) if name == "self")
        }
        Expr::Written(parts) if parts.iter().flatten().any(|text| text.contains("borrow")) => false,
        _ => value.parts().is_some_and(|parts| parts.into_iter().all(opens_only_self)),
    }
}

/// Whether a value would keep something open to change it while another part of the line may look at that.
pub fn stays_changing(line: &StmtKind, name: &str, value: &Expr) -> bool {
    opens_to_change(value)
        && line.values().iter().any(|one| without(one, name, When::Early) > Does::Names)
}

/// What a value does besides the part with this name.
fn without(value: &Expr, name: &str, when: When) -> Does {
    if matches!(value, Expr::Name(one) if one == name) {
        return Does::Nothing;
    }
    let Some(parts) = value.parts() else { return Does::Acts };
    let parts = parts.into_iter().map(|part| without(part, name, when)).max();

    // By the time that a line is printed, all of it is worked out.
    let itself = match value {
        Expr::Format { .. } if when == When::Late => Does::Names,
        _ => itself(value, when),
    };
    parts.unwrap_or(Does::Nothing).max(itself)
}
