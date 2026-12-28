//! Values.

use crate::lower::forms::Helper;

/// A value.
#[derive(Clone, Debug)]
pub enum Expr {
    Int(i64),
    Name(String),
    /// `function(args)`
    Call {
        function: String,
        args: Vec<Expr>,
    },
    /// `on.name(args)`
    Method {
        on: Box<Expr>,
        name: &'static str,
        args: Vec<Expr>,
    },
    /// A call of a helper.
    Help {
        helper: Helper,
        args: Vec<Expr>,
    },
}
