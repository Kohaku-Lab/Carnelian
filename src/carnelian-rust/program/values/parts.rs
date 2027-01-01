//! What stands in values: functions without a name, what happens to an error, and the pieces of a text.

use crate::program::{ErrorValue, Expr, ExprKind, Lent, Stmt, VarId};
use crate::types::Type;

impl Expr {
    /// Which of this call's arguments are returned with a worker result.
    pub fn returned_inputs(&self) -> Vec<usize> {
        match &self.kind {
            ExprKind::Call { returned, .. } => returned.clone(),
            _ => Vec::new(),
        }
    }
}

/// A function that looks at the variables around it.
#[derive(Clone, Debug)]
pub struct Closure {
    pub yields: bool,
    pub params: Vec<VarId>,
    /// Whether each of them has a type that was left open.
    pub opens: Vec<bool>,
    /// The variables around it that it looks at.
    pub looks: Vec<Expr>,
    /// The selected function of a forwarding adapter, bound before any call.
    pub forwarded: Option<VarId>,
    pub body: Vec<Stmt>,
    /// What stands behind the lines, for a `lambda`.
    pub value: Option<Expr>,
    pub gives: Type,
    /// Errors returned by this closure, independent of its enclosing function.
    pub raises: Vec<String>,
}

/// What happens when a value cannot be had.
#[derive(Clone, Debug)]
pub enum Rescue {
    /// The error goes to the caller.
    Pass,
    /// This error goes to the caller, with the first one as its cause.
    Other(Box<ErrorValue>),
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
    Value { value: Expr, spec: Box<Spec>, sizes: Vec<Expr> },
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
    pub sign: Option<char>,
    pub alternate: bool,
    pub radix: Option<char>,
    pub exponent: Option<char>,
    pub width: usize,
    pub takes_width: bool,
    pub takes_digits: bool,
    /// Whether zeros fill it up, behind the sign.
    pub has_zeros: bool,
    /// Whether commas stand between the thousands.
    pub is_grouped: bool,
    /// How many digits stand behind the point.
    pub digits: Option<usize>,
    pub is_percent: bool,
}

/// A call of a `@staticmethod` or `@classmethod` on a class or an enum.
#[derive(Clone, Debug)]
pub struct StaticCall {
    pub is_async: bool,
    pub class: String,
    pub name: String,
    /// What the open types of the class are.
    pub class_types: Vec<Type>,
    /// What those of the method are.
    pub types: Vec<Type>,
    pub args: Vec<Expr>,
    /// What the result looks at, when it is a `view`.
    pub lent: Option<Box<Lent>>,
    pub gives_own: Option<Box<Type>>,
    /// The object that it was called on, whose class may have another one.
    pub by: Option<Box<Expr>>,
}
