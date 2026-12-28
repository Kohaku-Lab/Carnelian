//! Values.

use crate::lower::forms::{Helper, Sign, Stmt};
use crate::program::Comparison;

/// A value.
#[derive(Clone, Debug)]
pub enum Expr {
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(String),
    Name(String),
    /// `()`
    Unit,
    /// `Vec::new()`
    NoItems,
    /// `Vec::<ty>::new()`, `ty` being the type of an item
    NoItemsOf(String),
    /// `vec![items]`
    Items(Vec<Expr>),
    /// `&value`
    Borrow(Box<Expr>),
    /// `&mut value`
    BorrowMut(Box<Expr>),
    /// `*value`
    Deref(Box<Expr>),
    /// `!value`
    Not(Box<Expr>),
    /// `value?`
    Try(Box<Expr>),
    /// `return value`, where a value would stand
    Return(Box<Expr>),
    /// `-value`
    Negate(Box<Expr>),
    /// `value as ty`
    Cast {
        value: Box<Expr>,
        ty: &'static str,
    },
    /// `left sign right`
    Binary {
        sign: Sign,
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

    /// `left sign right`.
    pub fn binary(left: Expr, sign: Sign, right: Expr) -> Expr {
        Expr::Binary { sign, left: Box::new(left), right: Box::new(right) }
    }

    /// `function(arg)`.
    pub fn call(function: &str, arg: Expr) -> Expr {
        Expr::Call { function: function.to_owned(), args: vec![arg] }
    }

    /// `!self`, in the shortest way to say it.
    pub fn turned(self) -> Expr {
        match self {
            Expr::Not(inner) => *inner,
            Expr::Binary { sign: Sign::Comparison(Comparison::Equal), left, right } => {
                Expr::Binary { sign: Sign::Comparison(Comparison::Differs), left, right }
            }
            Expr::Binary { sign: Sign::Comparison(Comparison::Differs), left, right } => {
                Expr::Binary { sign: Sign::Comparison(Comparison::Equal), left, right }
            }
            other => Expr::Not(Box::new(other)),
        }
    }

    /// `self.name(args)`.
    pub fn method(self, name: &'static str, args: Vec<Expr>) -> Expr {
        Expr::Method { on: Box::new(self), name, args }
    }
}
