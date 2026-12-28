//! Values with their types.

use crate::program::{Comparison, Logic, Op, VarId};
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
    /// An int as a float.
    ToFloat(Box<Expr>),
    Negate(Box<Expr>),
    /// Two ints, or two floats.
    Arithmetic {
        op: Op,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// A call of a function of this module.
    Call {
        function: String,
        args: Vec<Expr>,
    },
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
    Sort(Box<Sort>),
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

/// A list made from another: `element` for each `item` in `source` that meets the conditions.
#[derive(Clone, Debug)]
pub struct Comprehension {
    pub element: Expr,
    pub item: VarId,
    pub source: Expr,
    pub conditions: Vec<Expr>,
}

/// A list that is put in order where it stands.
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
