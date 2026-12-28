//! Operators, and how tightly they bind.

/// An operator between two values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Subtract,
    Multiply,
}

/// How tightly the `-` before a value binds, on the scale of `Op::binds`.
pub const NEGATE_BINDS: u8 = 30;

impl Op {
    /// Every operator.
    pub const ALL: [Op; 3] = [Op::Add, Op::Subtract, Op::Multiply];

    /// The operator as it is written.
    pub fn mark(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Subtract => "-",
            Op::Multiply => "*",
        }
    }

    /// How tightly it binds; the tighter one is done first.
    pub fn binds(self) -> u8 {
        match self {
            Op::Add | Op::Subtract => 10,
            Op::Multiply => 20,
        }
    }
}
