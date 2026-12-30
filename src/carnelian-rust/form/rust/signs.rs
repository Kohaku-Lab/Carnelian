//! Signs between two values.

use crate::program::{Comparison, Logic, Op};

/// A sign that Rust writes between two values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Op(Op),
    Comparison(Comparison),
    Logic(Logic),
}

impl Sign {
    /// The sign as Rust writes it.
    pub fn text(self) -> &'static str {
        match self {
            Sign::Op(Op::FloorDivide) => "/",
            Sign::Op(op) => op.mark(),
            Sign::Comparison(comparison) => comparison.mark(),
            Sign::Logic(Logic::And) => "&&",
            Sign::Logic(Logic::Or) => "||",
        }
    }

    /// Whether the value on the right is left out where the left one decides.
    pub fn may_stop_early(self) -> bool {
        matches!(self, Sign::Logic(_))
    }

    /// How tightly it binds, on the scale of `Op::binds`.
    pub fn binds(self) -> u8 {
        match self {
            Sign::Op(op) => op.binds(),
            Sign::Comparison(_) => 5,
            Sign::Logic(Logic::And) => 3,
            Sign::Logic(Logic::Or) => 2,
        }
    }
}
