//! Values.

use crate::lower::forms::{Helper, Stmt};
use crate::program::Op;

/// A value.
#[derive(Clone, Debug)]
pub enum Expr {
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(String),
    Name(String),
    /// `Vec::new()`
    NoItems,
    /// `Vec::<ty>::new()`, `ty` being the type of an item
    NoItemsOf(String),
    /// `vec![items]`
    Items(Vec<Expr>),
    /// `&value`
    Borrow(Box<Expr>),
    /// `*value`
    Deref(Box<Expr>),
    /// `-value`
    Negate(Box<Expr>),
    /// `value as ty`
    Cast {
        value: Box<Expr>,
        ty: &'static str,
    },
    /// `left op right`
    Binary {
        op: Op,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// `function(args)`
    Call {
        function: String,
        args: Vec<Expr>,
    },
    /// A call of a helper.
    Help {
        helper: Helper,
        args: Vec<Expr>,
    },
    /// `on.name(args)`
    Method {
        on: Box<Expr>,
        name: &'static str,
        args: Vec<Expr>,
    },
    /// `of.name`
    Field {
        of: Box<Expr>,
        name: String,
    },
    /// `|params| value`
    Closure {
        params: Vec<String>,
        value: Box<Expr>,
    },
    /// `if condition { yes } else { no }`
    Choose {
        condition: Box<Expr>,
        yes: Box<Expr>,
        no: Box<Expr>,
    },
    /// `{ body value }`
    Block {
        body: Vec<Stmt>,
        value: Box<Expr>,
    },
}

impl Expr {
    /// `&self`.
    pub fn borrow(self) -> Expr {
        Expr::Borrow(Box::new(self))
    }

    /// `self.name(args)`.
    pub fn method(self, name: &'static str, args: Vec<Expr>) -> Expr {
        Expr::Method { on: Box::new(self), name, args }
    }
}
