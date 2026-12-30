//! What each item of something is.

use crate::check::flow::Gone;
use crate::program::Expr;
use crate::source::Span;
use crate::syntax::tree::{Name, Pattern};
use crate::types::Type;

/// What an item is.
pub enum Part {
    /// A value, and what it is an item of, if that has a name.
    One { ty: Type, from: Option<Box<Expr>>, is_key: bool },
    /// Several values side by side.
    Several(Vec<Part>),
}

impl Part {
    /// An item of `list`.
    pub fn of(ty: Type, list: &Expr) -> Part {
        let ty = ty.held().clone();
        Part::One { ty, from: Some(Box::new(list.clone())), is_key: false }
    }

    /// A key of `dict`.
    pub fn key(ty: Type, dict: &Expr) -> Part {
        Part::One { ty, from: Some(Box::new(dict.clone())), is_key: true }
    }

    /// An item that comes from nowhere else.
    pub fn new(ty: Type) -> Part {
        Part::One { ty, from: None, is_key: false }
    }

    /// Whether an item can be unpacked into `count` names.
    pub fn unpacks(&self, count: usize) -> bool {
        match self {
            Part::One { ty: Type::List(_), .. } => true,
            Part::One { ty: Type::Tuple(parts), .. } => parts.len() == count,
            Part::One { .. } => false,
            Part::Several(parts) => parts.len() == count,
        }
    }

    /// Names for an item, or for each value of it. `count` says how many there are already.
    pub fn names(&self, span: Span, count: &mut usize) -> Pattern {
        match self {
            Part::One { .. } => {
                let known = ["one", "other", "third", "fourth"];
                let text = known.get(*count).map_or(format!("part_{count}"), |one| one.to_string());
                *count += 1;
                Pattern::Name(Name { text, span })
            }
            Part::Several(parts) => {
                Pattern::Several(parts.iter().map(|part| part.names(span, count)).collect())
            }
        }
    }

    /// Everything that items come from.
    pub fn places(&self) -> Vec<Gone> {
        match self {
            Part::One { from: Some(place), is_key, .. } => {
                vec![Gone { place: (**place).clone(), is_keys: *is_key }]
            }
            Part::One { .. } => vec![],
            Part::Several(parts) => parts.iter().flat_map(Part::places).collect(),
        }
    }
}
