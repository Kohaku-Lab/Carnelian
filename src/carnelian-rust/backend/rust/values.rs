//! Values.

use crate::backend::rust::helpers::path;
use crate::lower::forms::Expr;

/// The text of a value.
pub fn value(one: &Expr) -> String {
    match one {
        Expr::Int(number) => number.to_string(),
        Expr::Name(name) => name.clone(),
        Expr::Call { function, args } => format!("{function}({})", list(args)),
        Expr::Help { helper, args } => format!("{}({})", path(*helper), list(args)),
        Expr::Method { on, name, args } => format!("{}.{name}({})", receiver(on), list(args)),
    }
}

/// The text of a value that a method is called on. A number says its type there.
fn receiver(on: &Expr) -> String {
    match on {
        Expr::Int(number) if *number < 0 => format!("({number}_i64)"),
        Expr::Int(number) => format!("{number}_i64"),
        _ => value(on),
    }
}

/// Values with commas between them.
fn list(all: &[Expr]) -> String {
    all.iter().map(value).collect::<Vec<_>>().join(", ")
}
