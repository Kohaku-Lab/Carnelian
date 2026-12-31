//! What a file asks of the objects of a class, and which of its own classes cannot do it.

use std::collections::{BTreeMap, BTreeSet};

use crate::source::Span;

/// Something that a program may ask of any object of a class.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Shown,
    Compared,
    Written,
}

impl Ask {
    /// Each of them.
    pub const ALL: [Self; 3] = [Self::Shown, Self::Compared, Self::Written];

    /// How a message says that something cannot do it, and that a line does it.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Shown => ("is not written as text", "shows"),
            Self::Compared => ("cannot be compared", "compares"),
            Self::Written => ("cannot be represented in JSON", "writes"),
        }
    }
}

/// What a file knows of this.
#[derive(Clone, Debug, Default)]
pub struct Asks {
    /// The classes that it asks for it, each with the first line that does.
    pub wanted: BTreeMap<(String, Ask), usize>,
    /// The classes that the fields of its own ones lead to, for those that are a kind of another one.
    pub leads: BTreeMap<(String, Ask), BTreeSet<String>>,
    /// The fields because of which one of these cannot do it.
    pub lacking: Vec<Lacking>,
}

/// A field that keeps the objects of its class from doing something.
#[derive(Clone, Debug)]
pub struct Lacking {
    pub class: String,
    pub field: String,
    pub ask: Ask,
    pub span: Span,
}
