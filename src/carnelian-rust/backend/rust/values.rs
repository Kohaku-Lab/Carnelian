//! Values.

use crate::backend::rust::helpers::path;
use crate::backend::rust::statements::block;
use crate::backend::rust::text::Rust;
use crate::lower::forms::{Expr, Stmt};

/// How tightly `as` binds, on the scale of `Op::binds`.
const CAST: u8 = 25;
/// How tightly `-`, `*` and `&` before a value bind.
const PREFIX: u8 = 30;
/// How tightly a dot binds.
const DOT: u8 = 40;

/// The text of a value beside something that binds as tightly as `around`.
pub fn value(one: &Expr, around: u8) -> String {
    match one {
        Expr::Int(number) if *number < 0 => bracketed(number.to_string(), PREFIX, around),
        Expr::Int(number) => number.to_string(),
        Expr::Float(number) => format!("{number:?}"),
        Expr::Bool(one) => one.to_string(),
        Expr::Text(text) => format!("{text:?}"),
        Expr::Name(name) => name.clone(),

        Expr::NoItems => "Vec::new()".to_owned(),
        Expr::NoItemsOf(ty) => format!("Vec::<{ty}>::new()"),
        Expr::Items(items) => format!("vec![{}]", list(items)),

        Expr::Borrow(inner) => prefixed("&", inner, around),
        Expr::Deref(inner) => prefixed("*", inner, around),
        Expr::Negate(inner) => prefixed("-", inner, around),
        Expr::Cast { value: inner, ty } => {
            bracketed(format!("{} as {ty}", value(inner, CAST)), CAST, around)
        }
        Expr::Binary { op, left, right } => {
            let (left, right) = (value(left, op.binds()), value(right, op.binds() + 1));
            bracketed(format!("{left} {} {right}", op.mark()), op.binds(), around)
        }

        Expr::Call { function, args } => format!("{function}({})", list(args)),
        Expr::Help { helper, args } => format!("{}({})", path(*helper), list(args)),
        Expr::Method { on, name, args } => format!("{}.{name}({})", receiver(on), list(args)),
        Expr::Field { of, name } => format!("{}.{name}", value(of, DOT)),

        Expr::Closure { params, value: inner } => {
            bracketed(format!("|{}| {}", params.join(", "), value(inner, 0)), 0, around)
        }
        Expr::Choose { condition, yes, no } => {
            let (condition, yes, no) = (value(condition, 0), value(yes, 0), value(no, 0));
            bracketed(format!("if {condition} {{ {yes} }} else {{ {no} }}"), 0, around)
        }
        Expr::Block { body, value: last } => bracketed(lines(body, last), 0, around),
    }
}

/// A sign and the value behind it.
fn prefixed(sign: &str, inner: &Expr, around: u8) -> String {
    bracketed(format!("{sign}{}", value(inner, PREFIX)), PREFIX, around)
}

/// The text of a value that a method is called on. A number says its type there.
fn receiver(on: &Expr) -> String {
    match on {
        Expr::Int(number) if *number < 0 => format!("({number}_i64)"),
        Expr::Int(number) => format!("{number}_i64"),
        _ => value(on, DOT),
    }
}

/// Lines and the value behind them, in braces.
fn lines(body: &[Stmt], last: &Expr) -> String {
    let mut inside = Rust::default();
    block(&mut inside, 1, body);
    inside.line(1, &value(last, 0), None);

    format!("{{\n{}}}", inside.text)
}

/// Values with commas between them.
fn list(all: &[Expr]) -> String {
    all.iter().map(|one| value(one, 0)).collect::<Vec<_>>().join(", ")
}

/// `text`, with brackets when what is around it binds tighter than it does.
fn bracketed(text: String, binds: u8, around: u8) -> String {
    if binds < around {
        format!("({text})")
    } else {
        text
    }
}
