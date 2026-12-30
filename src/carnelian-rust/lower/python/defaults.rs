//! Defaults of parameters, as the binding of a file sees them.

use crate::lower::forms::{Expr, Way};
use crate::lower::stepped::shared;
use crate::program::{self, ExprKind};
use crate::types::is_of_project;

/// What stands for a default that Python has no way to write.
const ELSEWHERE: &str = "...";

/// A temporary string or object belongs to the call, not to a Python argument.
pub fn with_default(one: &program::Param, way: Way) -> Way {
    let made = one.default.as_ref().is_some_and(|d| matches!(d.value.kind, ExprKind::Call { .. }));
    match way {
        Way::Text | Way::Object if made => Way::Look,
        _ => way,
    }
}

/// A fresh collection literal stored behind a handle for each omitted argument.
pub fn shared_literal(value: Expr) -> Expr {
    match value {
        Expr::NoItems
        | Expr::NoEntries
        | Expr::NoMembers
        | Expr::Items(_)
        | Expr::Members(_)
        | Expr::Entries(_) => shared(value),
        _ => value,
    }
}

/// The value of a default inside of the binding. The types of what is empty in it are known from the
/// parameter, and the names of the file have a path before them.
pub fn inside(value: Expr) -> Expr {
    let one = |value: Box<Expr>| Box::new(inside(*value));
    let all = |values: Vec<Expr>| values.into_iter().map(inside).collect();

    match value {
        Expr::NoItemsOf(_) => Expr::NoItems,
        Expr::NoEntriesOf(_) => Expr::NoEntries,
        Expr::NoMembersOf(_) => Expr::NoMembers,
        Expr::Name(name) if name != "None" && name != "Box::new" => {
            let local = name.strip_prefix("self::").unwrap_or(&name);
            Expr::Name(format!("super::{local}"))
        }

        Expr::Items(items) => Expr::Items(all(items)),
        Expr::Members(items) => Expr::Members(all(items)),
        Expr::Tuple(parts) => Expr::Tuple(all(parts)),
        Expr::Entries(entries) => {
            let entries = entries.into_iter().map(|(key, one)| (inside(key), inside(one)));
            Expr::Entries(entries.collect())
        }

        Expr::Record { name, fields } => {
            let fields = fields.into_iter().map(|(field, value)| (field, inside(value)));
            let is_whole = is_of_project(&name);
            let name = if is_whole { name } else { format!("super::{name}") };
            Expr::Record { name, fields: fields.collect() }
        }

        Expr::Call { function, args } => {
            let outer = args.is_empty()
                && !is_of_project(&function)
                && !function.starts_with("String::")
                && !function.starts_with("Vec::")
                && !function.starts_with("carnelian_std::");
            let function = if outer { format!("super::{function}") } else { function };
            Expr::Call { function, args: all(args) }
        }

        Expr::Method { on, name, args } => Expr::Method { on: one(on), name, args: all(args) },
        Expr::Borrow(inner) => Expr::Borrow(one(inner)),
        Expr::Deref(inner) => Expr::Deref(one(inner)),
        Expr::Negate(inner) => Expr::Negate(one(inner)),
        value => value,
    }
}

/// How a default is shown to Python: as the program writes it, where that means the same there.
pub fn shown(default: &program::Default) -> String {
    match has_name(&default.value) {
        true => ELSEWHERE.to_owned(),
        false => default.written.clone(),
    }
}

/// Whether a value is made of something that the file gives a name.
fn has_name(value: &program::Expr) -> bool {
    match &value.kind {
        ExprKind::Call { .. }
        | ExprKind::Const(_)
        | ExprKind::ClassConst { .. }
        | ExprKind::Variant { .. } => true,
        _ => value.children().into_iter().any(has_name),
    }
}
