//! What is true, and what to do when a value cannot be had.

use crate::syntax::tree::Expr;

/// `and` or `or`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Logic {
    And,
    Or,
}

/// How two values are compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comparison {
    Equal,
    Differs,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    In,
    NotIn,
    Is,
    IsNot,
}

impl Comparison {
    /// Those that are written with a mark.
    pub const MARKS: [Comparison; 6] = [
        Comparison::Equal,
        Comparison::Differs,
        Comparison::Less,
        Comparison::LessOrEqual,
        Comparison::Greater,
        Comparison::GreaterOrEqual,
    ];

    /// The one that holds exactly where this does not. An order has none: no number is less than `nan` or not less.
    pub fn opposite(self) -> Option<Comparison> {
        match self {
            Comparison::Equal => Some(Comparison::Differs),
            Comparison::Differs => Some(Comparison::Equal),
            Comparison::In => Some(Comparison::NotIn),
            Comparison::NotIn => Some(Comparison::In),
            Comparison::Is => Some(Comparison::IsNot),
            Comparison::IsNot => Some(Comparison::Is),
            Comparison::Less | Comparison::LessOrEqual => None,
            Comparison::Greater | Comparison::GreaterOrEqual => None,
        }
    }

    /// The comparison as it is written.
    pub fn mark(self) -> &'static str {
        match self {
            Comparison::Equal => "==",
            Comparison::Differs => "!=",
            Comparison::Less => "<",
            Comparison::LessOrEqual => "<=",
            Comparison::Greater => ">",
            Comparison::GreaterOrEqual => ">=",
            Comparison::In => "in",
            Comparison::NotIn => "not in",
            Comparison::Is => "is",
            Comparison::IsNot => "is not",
        }
    }
}

/// What to do on failure or when a value is absent.
#[derive(Clone, Debug)]
pub enum Rescue {
    /// `or raise`: the error goes on to the caller.
    Pass,
    /// `or raise error`: this error goes to the caller, and the first one is its cause.
    Other(Box<Expr>),
    /// `or stop`: the program ends here.
    Stop,
    /// A replacement value on failure, or an empty handler for `fallback pass`.
    Fallback(Option<Box<Expr>>),
}
