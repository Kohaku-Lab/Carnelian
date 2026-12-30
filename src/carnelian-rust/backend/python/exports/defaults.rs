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
        let mut value = empty(&d.value).unwrap_or_else(|| inside(source.clone()));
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

/// An empty container whose element type comes from the binding's qualified signature.
fn empty(value: &program::Expr) -> Option<Expr> {
    match &value.kind {
        ExprKind::Own(inner) | ExprKind::View(inner) => empty(inner),
        ExprKind::List(items) if items.is_empty() => Some(Expr::NoItems),
        ExprKind::Dict(items) if items.is_empty() => Some(Expr::NoEntries),
        ExprKind::Set(items) if items.is_empty() => Some(Expr::NoMembers),
        _ => None,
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

/// A declaration path as seen from the inner binding module. A number with its type is none.
fn path(name: String) -> String {
    if !name.starts_with(|first: char| first.is_alphabetic() || first == '_') {
        return name;
    }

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

        Expr::Help { helper, args } => {
            Expr::Call { function: format!("super::crn::{}", helper.name()), args: all(args) }
        }
        Expr::HelpAs { helper, ty, args } => Expr::Call {
            function: format!("super::crn::{}::<{ty}>", helper.name()),
            args: all(args),
        },
        Expr::Call { function, args } => Expr::Call { function: path(function), args: all(args) },
        Expr::Method { on, name, args } => {
            Expr::Method { on: Box::new(inside(*on)), name, args: all(args) }
        }

        Expr::Written(parts) => {
            Expr::Written(parts.into_iter().map(|one| one.map_err(inside)).collect())
        }
        Expr::Borrow(inner) => inside(*inner).borrow(),
        Expr::Deref(inner) => inside(*inner).deref(),
        Expr::Negate(inner) => Expr::Negate(Box::new(inside(*inner))),
        other => other,
    }
}
