//! What a `match` compares a value with.

use crate::program::{Expr, Stmt, VarId};

/// One way through a `match`.
#[derive(Clone, Debug)]
pub struct Arm {
    pub case: Case,
    /// What has to hold besides.
    pub guard: Option<Expr>,
    pub body: Vec<Stmt>,
}

/// How a value has to be made. Its type is known.
#[derive(Clone, Debug)]
pub enum Case {
    /// Any value at all.
    Any,
    /// Any value, which the variable then has.
    Name(VarId),
    /// An invalid pattern during error recovery. It covers no value.
    Invalid,
    /// A typed literal with its comparison value and, when known, its exact coverage key.
    Compared {
        value: Box<Expr>,
        key: Option<String>,
    },
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(String),
    Bytes(Vec<u8>),
    /// `None`
    Nothing,
    /// A value that could be `None`, and is not.
    Some(Box<Case>),
    List {
        /// The first items.
        before: Vec<Case>,
        /// Whether there may be others behind them, which a variable may have as a new list.
        rest: Option<Option<VarId>>,
        /// The last items, behind the others.
        after: Vec<Case>,
    },
    Tuple(Vec<Case>),
    /// A class pattern. Only a more specific class needs a runtime test.
    Object {
        target: Option<crate::types::Type>,
        fields: Vec<(String, crate::types::Type, Case)>,
    },
    /// The positional fields of a Rust tuple struct.
    Wrapped {
        path: String,
        name: String,
        types: Vec<crate::types::Type>,
        parts: Vec<Case>,
    },
    /// One of an enum, with a case for each of its parts.
    Variant {
        of: String,
        name: String,
        types: Vec<crate::types::Type>,
        parts: Vec<Case>,
    },
    /// One of several.
    Either(Vec<Case>),
    /// A value that is made like this, which the variable then has.
    As(Box<Case>, VarId),
}

impl Case {
    /// The cases right inside this one.
    pub fn children(&self) -> Vec<&Case> {
        match self {
            Case::Some(inner) | Case::As(inner, _) => vec![inner],
            Case::List { before, after, .. } => before.iter().chain(after).collect(),
            Case::Object { fields, .. } => fields.iter().map(|(_, _, part)| part).collect(),
            Case::Wrapped { parts, .. } => parts.iter().collect(),
            Case::Either(all) | Case::Tuple(all) | Case::Variant { parts: all, .. } => {
                all.iter().collect()
            }
            _ => vec![],
        }
    }

    /// Text or byte literals sharing a position, optionally all wrapped in `Some`.
    pub fn slices(all: &[Case]) -> Option<(bool, Vec<&Case>)> {
        let optional = matches!(all.first()?, Case::Some(_));
        let items = all.iter().map(|case| match case {
            Case::Some(inner) if optional => Some(inner.as_ref()),
            _ if !optional => Some(case),
            _ => None,
        });
        let items = items.collect::<Option<Vec<_>>>()?;
        items
            .iter()
            .all(|case| matches!(case, Case::Text(_) | Case::Bytes(_)))
            .then_some((optional, items))
    }

    /// Whether a string or byte literal needs a test instead of a Rust pattern.
    pub fn needs_test(&self, is_outside: bool) -> bool {
        match self {
            Case::Compared { .. } | Case::Invalid => true,
            Case::Text(_) | Case::Bytes(_) => !is_outside,
            Case::Object { .. }
            | Case::List { .. }
            | Case::Tuple(_)
            | Case::Wrapped { .. }
            | Case::Variant { .. } => self.children().iter().any(|one| one.needs_test(false)),
            _ => self.children().iter().any(|one| one.needs_test(is_outside)),
        }
    }

    /// The variables that get something here.
    pub fn vars(&self) -> Vec<VarId> {
        let own = match self {
            Case::Name(var) | Case::As(_, var) => Some(*var),
            Case::List { rest: Some(Some(var)), .. } => Some(*var),
            _ => None,
        };

        // Each of several gives the same ones.
        let inner = match self {
            Case::Either(all) => all.first().map_or(Vec::new(), Case::vars),
            _ => self.children().into_iter().flat_map(Case::vars).collect(),
        };
        own.into_iter().chain(inner).collect()
    }
}
