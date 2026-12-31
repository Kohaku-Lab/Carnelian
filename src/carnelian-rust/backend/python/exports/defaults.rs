//! Defaults evaluated on the Python side of a function call.

use crate::backend::python::exports::declarations::Interface;
use crate::form::rust::{Expr, PyDefault, Way};
use crate::layout;
use crate::program::{self, ExprKind, Mode, Param, StmtKind};
use crate::types::{is_of_project, Type};

impl Interface<'_> {
    /// The Rust value of an omitted argument and its Python spelling.
    pub(super) fn default(&self, param: &Param, way: Way) -> Option<PyDefault> {
        let d = param.default.as_ref()?;
        let source = self.defaults.get(&d.value.span.start)?;
        let known = empty(&d.value).or_else(|| self.of_program(&d.value));
        let mut value = known.unwrap_or_else(|| inside(source.clone()));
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

        if literal && param.mode != Mode::Take && !way.is_placed() {
            value = Expr::call("crn::held", value);
        } else if way != Way::Text && matches!(value, Expr::Text(_)) && param.ty == Type::Str {
            value = value.to_text();
        }

        let written = if self.is_literal(&d.value) { d.written.clone() } else { "...".to_owned() };
        Some(PyDefault { value, written })
    }

    /// A text, `None`, or a call of the function that makes a default. They are the same however the lines
    /// of a function are written.
    fn of_program(&self, value: &program::Expr) -> Option<Expr> {
        match &value.kind {
            ExprKind::Give(inner) | ExprKind::Own(inner) | ExprKind::View(inner) => {
                self.of_program(inner)
            }
            ExprKind::Text(text) => Some(Expr::Text(text.clone())),
            ExprKind::Nothing if value.ty != Type::None => Some(Expr::name("None")),
            ExprKind::Call { function, .. } if self.made_for(value).is_some() => {
                Some(Expr::Call { function: path(layout::name(function)), args: Vec::new() })
            }
            _ => None,
        }
    }

    /// Whether the spelling of a default means the same in Python, without any name of the program.
    fn is_literal(&self, value: &program::Expr) -> bool {
        if let Some(written) = self.made_for(value) {
            return self.is_literal(written);
        }

        let is_known =
            [is_scalar, has_parts, is_only_seen_as].iter().any(|is_it| is_it(&value.kind));
        is_known && value.children().into_iter().all(|one| self.is_literal(one))
    }

    /// What the program writes for a default, when the compiler made a function for it at that place.
    fn made_for(&self, value: &program::Expr) -> Option<&program::Expr> {
        let ExprKind::Call { function, .. } = &value.kind else { return None };
        let is_it = |one: &&program::Function| one.name == *function && one.span == value.span;

        let made = self.program.functions.iter().find(is_it)?;
        match &made.body.last()?.kind {
            StmtKind::Return(written) => written.as_ref(),
            _ => None,
        }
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

/// Whether this is one number, text or the like, which Python writes in the same way.
fn is_scalar(kind: &ExprKind) -> bool {
    matches!(
        kind,
        ExprKind::Int(_)
            | ExprKind::BigInt(..)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Text(_)
            | ExprKind::Bytes(_)
            | ExprKind::Nothing
    )
}

/// Whether Python writes this in the same way when it does so with the parts.
fn has_parts(kind: &ExprKind) -> bool {
    matches!(
        kind,
        ExprKind::List(_)
            | ExprKind::Dict(_)
            | ExprKind::Set(_)
            | ExprKind::Tuple(_)
            | ExprKind::Negate(_)
            | ExprKind::Arithmetic { .. }
    )
}

/// Whether this is a value as another type has it, which the program does not write.
fn is_only_seen_as(kind: &ExprKind) -> bool {
    matches!(
        kind,
        ExprKind::Some(_)
            | ExprKind::AsAny(_)
            | ExprKind::Open { .. }
            | ExprKind::ToFloat(_)
            | ExprKind::Widened(_)
            | ExprKind::Narrowed(_)
            | ExprKind::Give(_)
            | ExprKind::View(_)
            | ExprKind::Own(_)
    )
}
