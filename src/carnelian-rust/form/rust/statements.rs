//! The lines of a function.

use crate::form::rust::{Expr, Sign};
use crate::source::Span;

/// A line, and the part of the `.crn` file it comes from.
#[derive(Clone, Debug)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

/// What a line is.
#[derive(Clone, Debug)]
pub enum StmtKind {
    /// `return value;`
    Return(Option<Expr>),
    /// `break;`
    Break,
    /// `continue;`
    Continue,
    /// `continue 'label;`
    ContinueAt(String),
    /// `enum name { case(ty) }`, for one of several errors, each of which `is_read` by somebody.
    OneOf { name: String, cases: Vec<(String, String)>, is_read: bool },
    /// `value`, as the value of the block.
    Last(Expr),
    /// `value;`
    Value(Expr),
    /// `let _ = value;`
    Unused(Expr),
    /// `let mut name: ty = value;`, or without a value that comes later
    Let { mutable: bool, name: String, ty: Option<String>, value: Option<Expr> },
    /// `let name = items;` with an iterator that is collected, or the `lines` with a loop that make the same.
    /// The type `is_known` where the function gives it at once, and is said otherwise.
    Collect {
        mutable: bool,
        name: String,
        ty: &'static str,
        items: Expr,
        is_known: bool,
        lines: Vec<Stmt>,
    },
    /// `let Some(name) = value else { otherwise };`
    LetSome { name: String, value: Expr, otherwise: Vec<Stmt> },
    /// A checked list pattern over a named slice.
    LetList { parts: Vec<String>, list: String, mutable: bool, location: String },
    /// `place = value;`
    Assign { place: Expr, value: Expr },
    /// `place += value;`, or the same with another sign
    Compute { place: Expr, sign: Sign, value: Expr },
    /// `'label: for pattern in source { body }`
    For {
        label: Option<String>,
        pattern: String,
        source: Expr,
        /// Whether the items come from a slice rather than a set or dictionary.
        is_slice: bool,
        /// Whether the source gives its items by itself, as far as that is known.
        is_iterator: bool,
        body: Vec<Stmt>,
    },
    /// `'label: while condition { body }`, or `loop { body }`
    While { label: Option<String>, condition: Option<Expr>, body: Vec<Stmt> },
    /// A line that the user wrote in Rust.
    Rust(String),
    /// Such a line that begins inside of a text, with all of its space.
    RustInText(String),
    /// `match subject { arms }`, behind what `takes` its value, such as `let name = `. The subject comes from the
    /// line `at`, if that is another one.
    Match { takes: Option<String>, subject: Expr, arms: Vec<Arm>, at: Option<Span> },
    /// `if condition { body } else { otherwise }`
    If { condition: Expr, body: Vec<Stmt>, otherwise: Vec<Stmt> },
}

impl Stmt {
    /// Whether something in this line leaves the block with this label.
    pub fn leaves(&self, label: &str) -> bool {
        // The label is free of anything that a debug text could change.
        format!("{self:?}").contains(&format!("Leave {{ label: \"{label}\""))
    }

    /// Whether something in this line says the name of a variable.
    pub fn says(&self, name: &str) -> bool {
        // A template says it in braces, alone or before how it is written.
        let all = format!("{self:?}");
        let ways = [format!("Name(\"{name}\")"), format!("{{{name}}}"), format!("{{{name}:")];
        ways.iter().any(|way| all.contains(way))
    }
}

/// `pattern if guard => { body }`.
#[derive(Clone, Debug)]
pub struct Arm {
    pub pattern: String,
    pub guard: Option<Expr>,
    pub body: Vec<Stmt>,
}

impl StmtKind {
    /// `place = value;` for a float, or `place += more;` where the value begins with the place.
    pub fn compute(place: Expr, value: Expr) -> Self {
        match value {
            Expr::Binary { sign: Sign::Op(op), left, right } if left.is_the_place(&place) => {
                StmtKind::Compute { place, sign: Sign::Op(op), value: *right }
            }
            value => StmtKind::Assign { place, value },
        }
    }
}
