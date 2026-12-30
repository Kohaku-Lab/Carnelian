//! Defaults evaluated on the Python side of a function call.

use crate::backend::python::exports::declarations::Interface;
use crate::form::rust::{Expr, PyDefault, Way};
use crate::program::{self, ExprKind, Mode, Param};
use crate::types::{is_of_project, Type};

impl Interface<'_> {
    /// The Rust value of an omitted argument and its Python spelling.
    pub(super) fn default(&self, param: &Param, way: Way) -> Option<PyDefault> {
        let d = param.default.as_ref()?;
        let source = self.defaults.get(&d.value.span.start)?;
        let mut value = inside(source.clone());
        let literal = matches!(
            value,
            Expr::NoItems
                | Expr::NoEntries
                | Expr::NoMembers
                | Expr::Items(_)
                | Expr::Entries(_)
                | Expr::Members(_)
                | Expr::Filled { .. }
        );

        if literal && param.mode != Mode::Take {
            value = Expr::call("crn::held", value);
        } else if way != Way::Text && matches!(value, Expr::Text(_)) && param.ty == Type::Str {
            value = value.to_text();
        }

        let written = if named(&d.value) { "...".to_owned() } else { d.written.clone() };
        Some(PyDefault { value, written })
    }
}

/// Whether the spelling of a default refers to something not defined in Python.
fn named(value: &program::Expr) -> bool {
    matches!(
        value.kind,
        ExprKind::Call { .. }
            | ExprKind::Const(_)
            | ExprKind::ClassConst { .. }
            | ExprKind::Variant { .. }
    ) || value.children().into_iter().any(named)
}

/// A declaration path as seen from the inner binding module.
fn path(name: String) -> String {
    let first = name.split("::").next().unwrap_or_default();
    if is_of_project(&name)
        || matches!(
            first,
            "std" | "carnelian_std" | "Vec" | "String" | "Some" | "None" | "Box" | "Option"
        )
    {
        return name;
    }
    let local = name.strip_prefix("self::").unwrap_or(&name);
    format!("super::{local}")
}

/// A default expression with names qualified and empty collection types inferred from its use.
fn inside(value: Expr) -> Expr {
    let all = |items: Vec<Expr>| items.into_iter().map(inside).collect();
    match value {
        Expr::NoItemsOf(_) => Expr::NoItems,
        Expr::NoEntriesOf(_) => Expr::NoEntries,
        Expr::NoMembersOf(_) => Expr::NoMembers,
        Expr::Name(name) => Expr::Name(path(name)),
        Expr::Items(items) => Expr::Items(all(items)),
        Expr::Tuple(items) => Expr::Tuple(all(items)),
        Expr::Members(items) => Expr::Members(all(items)),

        Expr::Entries(items) => {
            Expr::Entries(items.into_iter().map(|(k, v)| (inside(k), inside(v))).collect())
        }
        Expr::Record { name, fields } => Expr::Record {
            name: path(name),
            fields: fields.into_iter().map(|(k, v)| (k, inside(v))).collect(),
        },
        Expr::Call { function, args } => Expr::Call { function: path(function), args: all(args) },
        Expr::Method { on, name, args } => {
            Expr::Method { on: Box::new(inside(*on)), name, args: all(args) }
        }

        Expr::Borrow(inner) => inside(*inner).borrow(),
        Expr::Deref(inner) => inside(*inner).deref(),
        Expr::Negate(inner) => Expr::Negate(Box::new(inside(*inner))),
        other => other,
    }
}
