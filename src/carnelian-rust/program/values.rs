//! Values with their types.

use crate::program::Op;
use crate::source::Span;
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
    /// A parameter, or a name that was given a value.
    Local(String),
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
    Len(Box<Expr>),
    Comprehension(Box<Comprehension>),
    Sort(Box<Sort>),
    /// Something that is wrong. A program with one is never lowered.
    Broken,
}

/// A list made from another: `element` for each `name` in `source` that meets the conditions.
#[derive(Clone, Debug)]
pub struct Comprehension {
    pub element: Expr,
    pub name: String,
    pub source: Expr,
    pub conditions: Vec<Expr>,
}

/// A list that is put in order where it stands.
#[derive(Clone, Debug)]
pub struct Sort {
    pub list: String,
    /// The type of an item.
    pub item: Type,
    /// What to compare; without one, the items themselves.
    pub key: Option<Key>,
    pub reverse: Option<Expr>,
}

/// `value` for an item called `name`.
#[derive(Clone, Debug)]
pub struct Key {
    pub name: String,
    pub value: Expr,
}
