//! Values with their types.

use crate::program::{
    Closure, Comparison, Comprehension, ConstRef, DictComprehension, Exit, Iteration, Lent, Logic,
    Op, Piece, Rescue, RustCall, Sort, StaticCall, Test, VarId,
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

impl Expr {
    /// Whether evaluating this expression can suspend its enclosing function.
    pub fn waits(&self) -> bool {
        let mut waits = false;
        self.walk(&mut |one| {
            waits |= match &one.kind {
                ExprKind::Call { is_async, .. } | ExprKind::CallMethod { is_async, .. } => {
                    *is_async
                }
                ExprKind::CallStatic(call) => call.is_async,
                ExprKind::Rust(call) => call.is_async,
                _ => false,
            };
        });
        waits
    }
}

/// Where a value comes from.
#[derive(Clone, Debug)]
pub enum ExprKind {
    Int(i64),
    /// The digits and base of a literal beyond the range of int.
    BigInt(String, u32),
    Float(f64),
    Bool(bool),
    Text(String),
    Bytes(Vec<u8>),
    /// A value that the file gives a name.
    Const(ConstRef),
    /// A constant that belongs to a class or an enum.
    ClassConst {
        of: String,
        name: String,
        lazy: bool,
        /// The object that it was asked of, whose class may have another one.
        by: Option<Box<Expr>>,
    },
    Local(VarId),
    /// `value`, held by a variable while `body` is worked out
    Hold {
        var: VarId,
        value: Box<Expr>,
        body: Box<Expr>,
    },
    /// A source held for a generator, released if a later source fails to open.
    Acquire {
        var: VarId,
        value: Box<Expr>,
        body: Box<Expr>,
        release: Option<Box<crate::program::Failing>>,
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
    /// A value that a function only borrows: what is in the object, and not the object.
    View(Box<Expr>),
    /// The thing itself, for a parameter that is `own`.
    Own(Box<Expr>),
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
    /// A manual step or explicit close of a producer.
    Iterate(Iteration, Vec<Expr>),
    /// A call of such a function.
    CallValue {
        of: Box<Expr>,
        args: Vec<Expr>,
    },
    /// A call of a method of this module.
    CallMethod {
        is_async: bool,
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
        gives_own: Option<Box<Type>>,
    },
    /// A call of a `@staticmethod` or `@classmethod` on a class or an enum.
    CallStatic(Box<StaticCall>),
    /// A call of a function of this module.
    Call {
        is_async: bool,
        /// Borrowed inputs that travel back alongside a spawned call's successful result.
        returned: Vec<usize>,
        function: String,
        /// What its open types are, and whether its arguments tell that.
        types: Vec<Type>,
        is_told: bool,
        args: Vec<Expr>,
        lent: Option<Box<Lent>>,
        gives_own: Option<Box<Type>>,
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
    Fixed(Vec<Expr>),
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
    /// The two arms of an expression with an `except Exception` handler.
    Fallback {
        number: usize,
        yes: Box<Expr>,
        no: Box<Expr>,
        errors: Vec<String>,
        concrete: Vec<(String, Type)>,
    },
    /// A call that may raise one of `raises`, and what happens then.
    Handled {
        call: Box<Expr>,
        raises: Vec<String>,
        how: Rescue,
        exit: Exit,
    },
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
    /// A method that consumes a walk incrementally, not a finished list.
    Feed {
        method: Method,
        of: Box<Expr>,
        items: Box<Expr>,
    },
    Comprehension(Box<Comprehension>),
    DictComprehension(Box<DictComprehension>),
    SetComprehension(Box<Comprehension>),
    Sort(Box<Sort>),
    /// A new list in order.
    Sorted(Box<Sort>),
    /// The item that would be the first in this order.
    Best(Box<Sort>),
    /// Whether something holds for one item, or for all of them.
    Test(Box<Test>),
    /// A text with values in it.
    Format(Vec<Piece>),
    /// Something that is wrong. A program with one is never lowered.
    Broken,
}
