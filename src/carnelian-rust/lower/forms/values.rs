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
    /// The number of a line of the `.crn` file for a message, or nothing when nobody keeps that file.
    Line(Option<usize>),
    /// `()`
    Unit,
    /// `Vec::new()`
    NoItems,
    /// `Vec::<ty>::new()`, `ty` being the type of an item
    NoItemsOf(String),
    /// `vec![items]`
    Items(Vec<Expr>),
    /// `[items]`
    Array(Vec<Expr>),
    /// `IndexMap::new()`
    NoEntries,
    /// `IndexMap::<types>::new()`, `types` being those of a key and a value
    NoEntriesOf(String),
    /// `IndexMap::from([(key, value)])`
    Entries(Vec<(Expr, Expr)>),
    /// `from..to`, without an end if there is none
    Range {
        from: Box<Expr>,
        to: Option<Box<Expr>>,
    },
    /// `format!(template, args)`, or `println!`
    Format {
        prints: bool,
        template: String,
        args: Vec<Expr>,
    },
    /// `&value`
    Borrow(Box<Expr>),
    /// `&mut value`
    BorrowMut(Box<Expr>),
    /// `*value`
    Deref(Box<Expr>),
    /// `!value`
    Not(Box<Expr>),
    /// `let Some(name) = value`, where a condition stands
    IsSome {
        name: String,
        value: Box<Expr>,
    },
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
        name: String,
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

    /// The name of something.
    pub fn name(name: &str) -> Expr {
        Expr::Name(name.to_owned())
    }

    /// `*self`.
    pub fn deref(self) -> Expr {
        Expr::Deref(Box::new(self))
    }

    /// `self as ty`.
    pub fn cast(self, ty: &'static str) -> Expr {
        Expr::Cast { value: Box::new(self), ty }
    }

    /// `function(arg)`.
    pub fn call(function: &str, arg: Expr) -> Expr {
        Expr::Call { function: function.to_owned(), args: vec![arg] }
    }

    /// Whether it is a name or a field of one, which costs nothing to find.
    pub fn is_simple(&self) -> bool {
        match self {
            Expr::Name(_) => true,
            Expr::Field { of, .. } => of.is_simple(),
            _ => false,
        }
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
    pub fn method(self, name: &str, args: Vec<Expr>) -> Expr {
        Expr::Method { on: Box::new(self), name: name.to_owned(), args }
    }
}
