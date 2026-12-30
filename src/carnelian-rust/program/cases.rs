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
            Case::Wrapped { parts, .. } => parts.iter().collect(),
            Case::Either(all) | Case::Tuple(all) | Case::Variant { parts: all, .. } => {
                all.iter().collect()
            }
            _ => vec![],
        }
    }

    /// The texts of these cases, if they are nothing else, and whether each could also be `None`.
    pub fn texts(all: &[Case]) -> Option<(bool, Vec<&String>)> {
        let plain = |one: &'_ Case| matches!(one, Case::Text(_));
        let is_some = all.iter().all(|one| matches!(one, Case::Some(inner) if plain(inner)));

        let texts = all.iter().map(|one| match one {
            Case::Text(text) if !is_some => Some(text),
            Case::Some(inner) if is_some => match &**inner {
                Case::Text(text) => Some(text),
                _ => None,
            },
            _ => None,
        });
        texts.collect::<Option<Vec<&String>>>().map(|texts| (is_some, texts))
    }

    /// Whether a text stands in it where Rust has no pattern for that: inside of something else. With
    /// `is_outside` the case itself is in none.
    pub fn has_text_inside(&self, is_outside: bool) -> bool {
        match self {
            Case::Text(_) => !is_outside,
            Case::List { .. } | Case::Tuple(_) | Case::Wrapped { .. } | Case::Variant { .. } => {
                self.children().iter().any(|one| one.has_text_inside(false))
            }
            _ => self.children().iter().any(|one| one.has_text_inside(is_outside)),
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
