//! Values with their types.

use crate::program::{
    Comparison, Comprehension, DictComprehension, Lent, Logic, Op, RustCall, Sort, Stmt, Test,
    VarId,
};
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
    Bytes(Vec<u8>),
    /// A value that the file gives a name.
    Const(String),
    /// A constant that belongs to a class or an enum.
    ClassConst {
        of: String,
        name: String,
    },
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
    /// A test for one of an enum.
    IsVariant {
        of: Box<Expr>,
        variant: String,
    },
    /// A test of a dynamic value against a type.
    IsInstance {
        of: Box<Expr>,
        target: Type,
    },
    /// An int as a float.
    ToFloat(Box<Expr>),
    /// The scalar being wrapped in a distinct type.
    Distinct(Box<Expr>),
    /// A number that has only so much room, as an int or a float.
    Widened(Box<Expr>),
    /// An int or a float where there is only so much room. The program stops when it does not fit.
    Narrowed(Box<Expr>),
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
    /// Nothing at all, where a line does nothing.
    Unit,
    /// A value as any of several types.
    AsAny(Box<Expr>),
    /// A value for an open parameter, declared as `T | None` when `optional` is true and `T` otherwise.
    Open {
        value: Box<Expr>,
        optional: bool,
    },
    /// A function that is a value.
    Closure(Box<Closure>),
    /// A call of such a function.
    CallValue {
        of: Box<Expr>,
        args: Vec<Expr>,
    },
    /// A call of a method of this module.
    CallMethod {
        class: String,
        name: String,
        of: Box<Expr>,
        /// Whether it changes `of`.
        changes: bool,
        /// The types that nothing but the program says.
        types: Vec<Type>,
        args: Vec<Expr>,
        /// What the result looks at, when it is a `view`.
        lent: Option<Box<Lent>>,
    },
    /// A call of a function of this module.
    Call {
        function: String,
        /// What its open types are, and whether its arguments tell that.
        types: Vec<Type>,
        is_told: bool,
        args: Vec<Expr>,
        lent: Option<Box<Lent>>,
    },
    /// A call of a function or a method of a crate.
    Rust(Box<RustCall>),
    /// A new object, with a value for each field. For those at the places `left_out` it is the one that the
    /// class says.
    Make {
        class: String,
        left_out: Vec<usize>,
        args: Vec<Expr>,
    },
    /// A new object in `__init__`, with a value for each field.
    Fields {
        class: String,
        args: Vec<Expr>,
    },
    Field {
        of: Box<Expr>,
        name: String,
    },
    List(Vec<Expr>),
    Set(Vec<Expr>),
    Tuple(Vec<Expr>),
    /// The value at a place in a tuple.
    Part {
        of: Box<Expr>,
        at: usize,
    },
    /// One of an enum, with a value for each of its parts.
    Variant {
        of: String,
        name: String,
        args: Vec<Expr>,
    },
    Dict(Vec<(Expr, Expr)>),
    /// A fresh list or dict made from successive collections of the same type.
    Spread(Vec<Expr>),
    /// Named arguments from one or more dictionaries, with the names already taken.
    Options {
        parts: Vec<Expr>,
        reserved: Vec<String>,
    },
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
        step: Option<Box<Expr>>,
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
        exit: Exit,
    },
    /// Stands where a value would, and goes away from here instead.
    Leave(Rescue, Exit),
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
    SetComprehension(Box<Comprehension>),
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

/// A function that looks at the variables around it.
#[derive(Clone, Debug)]
pub struct Closure {
    pub params: Vec<VarId>,
    /// Whether each of them has a type that was left open.
    pub opens: Vec<bool>,
    /// The variables around it that it looks at.
    pub looks: Vec<Expr>,
    pub body: Vec<Stmt>,
    /// What stands behind the lines, for a `lambda`.
    pub value: Option<Expr>,
    pub gives: Type,
    /// The error that it may raise, where a crate asks for one that may.
    pub raises: Option<String>,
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

/// Who gets an error that is raised.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    Caller,
    /// The `try` with this number, which has an `except` for it.
    Try(usize),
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
    /// Whether to write the value as in a program.
    pub repr: bool,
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
