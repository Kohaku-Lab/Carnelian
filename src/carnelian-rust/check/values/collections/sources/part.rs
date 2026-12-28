//! What each item of something is.

use crate::check::flow::Gone;
use crate::program::Expr;
use crate::types::Type;

/// What an item is.
pub enum Part {
    /// A value, and what it is an item of, if that has a name.
    One { ty: Type, from: Option<Expr>, is_key: bool },
    /// Several values side by side.
    Several(Vec<Part>),
}

impl Part {
    /// An item of `list`.
    pub fn of(ty: Type, list: &Expr) -> Part {
        Part::One { ty, from: Some(list.clone()), is_key: false }
    }

    /// A key of `dict`.
    pub fn key(ty: Type, dict: &Expr) -> Part {
        Part::One { ty, from: Some(dict.clone()), is_key: true }
    }

    /// An item that comes from nowhere else.
    pub fn new(ty: Type) -> Part {
        Part::One { ty, from: None, is_key: false }
    }

    /// Everything that items come from.
    pub fn places(&self) -> Vec<Gone> {
        match self {
            Part::One { from: Some(place), is_key, .. } => {
                vec![Gone { place: place.clone(), is_keys: *is_key }]
            }
            Part::One { .. } => vec![],
            Part::Several(parts) => parts.iter().flat_map(Part::places).collect(),
        }
    }
}
