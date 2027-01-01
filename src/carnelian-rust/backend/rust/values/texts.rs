//! Texts with values in them, and what stops with one.

use crate::backend::rust::values::value::{more, value};
use crate::form::rust::Expr;

/// A text that is printed or given. That of one value has a shorter name.
pub fn said(prints: bool, template: &str, args: &[Expr], around: u8) -> String {
    match args {
        [one] if !prints && template == "{}" => {
            value(&one.clone().method("to_string", vec![]), around)
        }
        _ if prints => format!("println!({template:?}{})", more(args)),
        _ => format!("format!({template:?}{})", more(args)),
    }
}

/// An assertion or an unconditional stop, with the same message in either case.
pub fn assertion(condition: &Expr, template: &str, args: &[Expr]) -> String {
    if let Expr::Bool(false) = condition {
        return format!("panic!({template:?}{})", more(args));
    }
    let asked = value(condition, 0);
    let text = format!("assert!({asked}, {template:?}{})", more(args));

    // Nobody else breaks a line that has a long text in it.
    if text.len() < 90 {
        return text;
    }
    let args = args.iter().map(|arg| format!("    {},\n", value(arg, 0)));
    format!("assert!(\n    {asked},\n    {template:?},\n{})", args.collect::<String>())
}
