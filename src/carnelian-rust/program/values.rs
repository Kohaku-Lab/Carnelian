//! Values with their types.

use crate::imports::Shape;
use crate::program::{Comparison, Logic, Op, RustCall, VarId};
use crate::source::Span;
use crate::types::builtins::{Function, Method};
use crate::types::Type;

/// A value, what it is, and where it stands.
#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub ty: Type,
    pub span: Span,
}

/// Where a value comes from.
#[derive(Clone, Debug)]
pub enum ExprKind {
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(String),
    Local(VarId),
    /// `value`, held by a variable while `body` is worked out
    Hold {
        var: VarId,
        value: Box<Expr>,
        body: Box<Expr>,
    },
    /// `None`
    Nothing,
    /// A value where it could be `None`.
    Some(Box<Expr>),
    /// A value that could be `None`, where it is not.
    Known(Box<Expr>),
    /// `of is None`, or `of is not None`
    IsNone {
        of: Box<Expr>,
        is_not: bool,
    },
    /// An int as a float.
    ToFloat(Box<Expr>),
    Negate(Box<Expr>),
    /// Two ints, or two floats.
    Arithmetic {
        op: Op,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// A value that a function gets to change: always a place.
    Lend(Box<Expr>),
    /// A value that a function gets to keep.
    Give(Box<Expr>),
    /// A call of a method of this module.
    CallMethod {
        class: String,
        name: String,
        of: Box<Expr>,
        /// Whether it changes `of`.
        changes: bool,
        args: Vec<Expr>,
    },
    /// A call of a function of this module.
    Call {
        function: String,
        args: Vec<Expr>,
    },
    /// A call of a function or a method of a crate.
    Rust(Box<RustCall>),
    /// A new object, with a value for each field.
    Make {
        class: String,
        args: Vec<Expr>,
    },
    Field {
        of: Box<Expr>,
        name: String,
    },
    List(Vec<Expr>),
    Dict(Vec<(Expr, Expr)>),
    /// The value of a dict for a key.
    Entry {
        of: Box<Expr>,
        key: Box<Expr>,
    },
    /// A text or a list, several times behind each other.
    Repeat {
        of: Box<Expr>,
        times: Box<Expr>,
    },
    /// Two texts or two lists, one behind the other.
    Join {
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Index {
        of: Box<Expr>,
        at: Box<Expr>,
    },
    Slice {
        of: Box<Expr>,
        from: Option<Box<Expr>>,
        to: Option<Box<Expr>>,
    },
    /// Whether `item` is one of a list, or a part of a text.
    Contains {
        of: Box<Expr>,
        item: Box<Expr>,
    },
    /// Whether a value counts as true.
    Truth(Box<Expr>),
    Not(Box<Expr>),
    /// `and` or `or` of two bools.
    Logic {
        op: Logic,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// Two values of one type, or an int and a float.
    Compare {
        op: Comparison,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Choice {
        condition: Box<Expr>,
        yes: Box<Expr>,
        no: Box<Expr>,
    },
    /// A call that may raise one of `raises`, and what happens then.
    Handled {
        call: Box<Expr>,
        raises: Vec<String>,
        how: Rescue,
    },
    /// Stands where a value would, and goes away from here instead.
    Leave(Rescue),
    /// A function of the language.
    Builtin {
        function: Function,
        args: Vec<Expr>,
    },
    /// A method of the language.
    Method {
        method: Method,
        of: Box<Expr>,
        args: Vec<Expr>,
    },
    Comprehension(Box<Comprehension>),
    DictComprehension(Box<DictComprehension>),
    Sort(Box<Sort>),
    /// A new list in order.
    Sorted(Box<Sort>),
    /// Whether something holds for one item, or for all of them.
    Test(Box<Test>),
    /// A text with values in it.
    Format(Vec<Piece>),
    /// Something that is wrong. A program with one is never lowered.
    Broken,
}

/// What happens when a value cannot be had.
#[derive(Clone, Debug)]
pub enum Rescue {
    /// The error goes to the caller.
    Pass,
    /// This error goes to the caller, with the first one as its cause.
    Other(Box<Expr>),
    /// The program ends.
    Stop,
}

/// A list with an `element` for each item.
#[derive(Clone, Debug)]
pub struct Comprehension {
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

/// A part of a text with values in it.
#[derive(Clone, Debug)]
pub enum Piece {
    Text(String),
    Value { value: Expr, spec: Spec },
}

/// How a value is written in a text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spec {
    /// What fills up the width.
    pub fill: Option<char>,
    /// `<`, `>` or `^`.
    pub align: Option<char>,
    pub width: usize,
    /// Whether zeros fill it up, behind the sign.
    pub has_zeros: bool,
    /// Whether commas stand between the thousands.
    pub is_grouped: bool,
    /// How many digits stand behind the point.
    pub digits: Option<usize>,
    pub is_percent: bool,
}

/// What is gone through, and what each item is called.
#[derive(Clone, Debug)]
pub struct Each {
    pub items: Vec<VarId>,
    pub source: Source,
    pub conditions: Vec<Expr>,
}

/// What can be gone through.
#[derive(Clone, Debug)]
pub enum Source {
    List(Expr),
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
    /// Several things side by side, up to the end of the shortest.
    Zip(Vec<Source>),
    /// The characters of a text.
    Chars(Expr),
    /// The keys of a dict.
    Keys(Expr),
    /// The values of a dict.
    Values(Expr),
    /// The keys of a dict with their values.
    Items(Expr),
    /// What an iterator of a crate gives, which is an `item` in Rust.
    Rust {
        of: Expr,
        item: Shape,
    },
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
