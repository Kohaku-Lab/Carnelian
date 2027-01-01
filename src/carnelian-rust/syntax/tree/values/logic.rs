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

/// What stands behind the `or` of `value or raise`.
#[derive(Clone, Debug)]
pub enum Rescue {
    /// `raise`: the error goes on to the caller.
    Pass,
    /// `raise error`: this error goes to the caller, and the first one is its cause.
    Other(Box<Expr>),
    /// `stop`: the program ends here.
    Stop,
}
