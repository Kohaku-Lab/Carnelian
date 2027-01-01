//! Going through something: what it is, what each item is called, and what is made of them.

use crate::imports::Shape;
use crate::program::{Exit, Expr, Rescue, VarId};
use crate::source::Span;
use crate::types::Type;

/// A list with an `element` for each item.
#[derive(Clone, Debug)]
pub struct Comprehension {
    pub together: bool,
    pub element: Expr,
    pub each: Each,
}

/// A dict with a `key` and a `value` for each item.
#[derive(Clone, Debug)]
pub struct DictComprehension {
    pub key: Expr,
    pub value: Expr,
    pub each: Each,
}

/// `condition` for the items, up to the first that decides.
#[derive(Clone, Debug)]
pub struct Test {
    /// Whether it has to hold for all of them; otherwise one is enough.
    pub is_all: bool,
    pub condition: Expr,
    pub each: Each,
}

/// What is gone through, and what each item is called.
#[derive(Clone, Debug)]
pub struct Each {
    /// Every name for an item or a part of one.
    pub items: Vec<VarId>,
    /// The same names for each thing that is gone through, as its items are made.
    pub slots: Vec<Slot>,
    pub source: Source,
    /// Destructuring of the current item before any filter runs.
    pub bindings: Vec<crate::program::Stmt>,
    pub conditions: Vec<Expr>,
    pub next: Option<Box<Each>>,
}

/// What gets a value: one variable, or one for each part of a tuple.
#[derive(Clone, Debug)]
pub enum Slot {
    One(VarId),
    Several(Vec<Slot>),
    /// A list whose length is checked at the target.
    List(Vec<Slot>, Span),
}

impl Slot {
    /// Whether a length check is needed before the variables are used.
    pub fn has_list(&self) -> bool {
        match self {
            Slot::One(_) => false,
            Slot::Several(slots) => slots.iter().any(Slot::has_list),
            Slot::List(..) => true,
        }
    }
}

/// What can be gone through.
#[derive(Clone, Debug)]
pub enum Source {
    List(Expr),
    /// `map` or `filter`, one item at a time.
    Applied(Box<Comprehension>),
    /// `range(from, to, step)`
    Range {
        from: Option<Box<Expr>>,
        to: Box<Expr>,
        step: Option<Box<Expr>>,
    },
    /// The items of something with their numbers, from `from` on.
    Enumerate {
        of: Box<Source>,
        from: Option<Expr>,
    },
    /// The items of a list or of a range from the last to the first.
    Reversed(Box<Source>),
    /// A reverse list walk with the starting length fixed at construction.
    Backward {
        list: Expr,
        count: Expr,
    },
    /// Several things side by side, up to the end of the shortest.
    Zip(Vec<Source>, Option<Box<Expr>>),
    /// The characters of a text.
    Chars(Expr),
    /// What a set holds.
    Set(Expr),
    /// The numbers of bytes.
    Bytes(Expr, Type),
    /// The keys of a dict.
    Keys(Expr),
    /// The values of a dict.
    Values(Expr),
    /// The keys of a dict with their values.
    Items(Expr),
    /// An iterator of the language, with errors on advancing or closing.
    Iter {
        of: Expr,
        ty: Type,
        fails: Option<Failing>,
    },
    /// What an iterator of a crate gives, which is an `item` in Rust.
    Rust {
        of: Expr,
        item: Shape,
        ty: Type,
        fails: Option<Failing>,
    },
}

/// What happens when an item of an iterator cannot be had.
#[derive(Clone, Debug)]
pub struct Failing {
    pub errors: Vec<String>,
    pub how: Rescue,
    pub exit: Exit,
}

/// A list and its order.
#[derive(Clone, Debug)]
pub struct Sort {
    pub list: Expr,
    /// The type of an item.
    pub ty: Type,
    /// What to compare; without one, the items themselves.
    pub key: Option<Key>,
    pub reverse: Option<Expr>,
}

/// `value` for an `item`.
#[derive(Clone, Debug)]
pub struct Key {
    pub item: VarId,
    pub value: Expr,
}
