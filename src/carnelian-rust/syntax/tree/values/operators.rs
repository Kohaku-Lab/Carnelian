//! Operators, and how tightly they bind.

/// An operator between two values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Subtract,
    Multiply,
    Divide,
    FloorDivide,
    Remainder,
    Power,
    /// `|`
    Either,
    /// `&`
    Both,
    /// `^`
    Differ,
    /// `<<`
    Left,
    /// `>>`
    Right,
}

/// How tightly the `-` before a value binds, on the scale of `Op::binds`.
pub const NEGATE_BINDS: u8 = 30;

impl Op {
    /// Every operator.
    pub const ALL: [Op; 12] = [
        Op::Add,
        Op::Subtract,
        Op::Multiply,
        Op::Divide,
        Op::FloorDivide,
        Op::Remainder,
        Op::Power,
        Op::Either,
        Op::Both,
        Op::Differ,
        Op::Left,
        Op::Right,
    ];

    /// The operator as it is written.
    pub fn mark(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Subtract => "-",
            Op::Multiply => "*",
            Op::Divide => "/",
            Op::FloorDivide => "//",
            Op::Remainder => "%",

            Op::Power => "**",
            Op::Either => "|",
            Op::Both => "&",
            Op::Differ => "^",
            Op::Left => "<<",
            Op::Right => ">>",
        }
    }

    /// The mark that changes a place by it, such as `+=`.
    pub fn update_mark(self) -> &'static str {
        match self {
            Op::Add => "+=",
            Op::Subtract => "-=",
            Op::Multiply => "*=",
            Op::Divide => "/=",
            Op::FloorDivide => "//=",
            Op::Remainder => "%=",

            Op::Power => "**=",
            Op::Either => "|=",
            Op::Both => "&=",
            Op::Differ => "^=",
            Op::Left => "<<=",
            Op::Right => ">>=",
        }
    }

    /// How tightly it binds; the tighter one is done first.
    pub fn binds(self) -> u8 {
        match self {
            Op::Either => 6,
            Op::Differ => 7,
            Op::Both => 8,
            Op::Left | Op::Right => 9,
            Op::Add | Op::Subtract => 10,
            Op::Multiply | Op::Divide | Op::FloorDivide | Op::Remainder => 20,
            Op::Power => 40,
        }
    }
}
