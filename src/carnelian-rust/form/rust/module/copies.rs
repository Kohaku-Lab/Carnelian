//! What a program copies, and why.

use crate::source::Span;
use crate::types::Type;

/// A value that is copied, because something else keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct Copy {
    pub span: Span,
    pub ty: Type,
    pub why: Why,
    /// Whether a loop comes there again and again.
    pub is_repeated: bool,
}

/// A text index that walks characters from the start.
#[derive(Clone, Debug, PartialEq)]
pub struct Scan {
    pub span: Span,
    /// Whether a loop comes there again and again.
    pub is_repeated: bool,
}

/// Why a value cannot be given away. The names are as the program writes them.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// It is in something that keeps it.
    PartOf(String),
    /// It is an item of what is gone through, if that has a name.
    ItemOf(Option<String>),
    /// It is a parameter that is only lent. With its type when `take` would be enough to keep it.
    Lent(String, Option<Type>),
    /// A line behind this one needs it.
    NeededAt(String, Span),
    /// The next turn of the loop needs it.
    NeededAgain(String),
    /// What is gone through, or looked at, changes meanwhile.
    Changes,
    /// A new list has items of lists that stay.
    Together,
    /// A dict keeps the key of a new entry.
    NewKey,
    /// It is there for as long as the program runs.
    Constant,
    /// It is a slice of a text or bytes value, which keeps it (if named).
    Slice(Option<String>),
    /// Something else keeps it.
    Kept,
}
