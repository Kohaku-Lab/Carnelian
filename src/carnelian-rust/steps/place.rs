//! Where something is: in a slot, or a step further in.

use crate::steps::{Body, Slot};
use crate::types::Type;

/// A slot, and the way from there to a part of what is in it.
#[derive(Clone, Debug)]
pub struct Place {
    pub root: Slot,
    pub path: Vec<Link>,
}

/// One step into something. A number or a key was worked out before, so the place stays the same.
#[derive(Clone, Debug)]
pub enum Link {
    Field(String),
    Part(usize),
    Item(Slot),
    Key(Slot),
    /// What is in a value that could be `None`, where it is not.
    Known,
}

/// What a value is made like.
#[derive(Clone, Debug)]
pub enum Shape {
    Some,
    Variant { of: String, name: String },
}

/// What comes of each entry of a dict. A set has only keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Keys,
    Values,
    Pairs,
}

/// A function that only lends what it gives.
#[derive(Clone, Debug)]
pub struct LentBy {
    pub name: String,
    /// Whether the list is new, and only the things in it are lent.
    pub is_list: bool,
}

impl Place {
    /// The getter of an open type supplies a value, not a reference to a field.
    pub fn getter(&self, body: &Body) -> Option<&str> {
        match (&body.slots[self.root].ty, self.path.as_slice()) {
            (Type::Any(..) | Type::Param(_), [Link::Field(name)]) => Some(name),
            _ => None,
        }
    }

    /// All that is in a slot.
    pub fn of(root: Slot) -> Self {
        Self { root, path: Vec::new() }
    }
}
