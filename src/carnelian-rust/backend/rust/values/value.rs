//! Values.

use crate::backend::rust::helpers::path;
use crate::backend::rust::statements::block;
use crate::backend::rust::text::Rust;
use crate::backend::rust::values::heads::head;
use crate::backend::rust::values::holding::of_items;
use crate::backend::rust::values::written::written;
use crate::form::rust::{Expr, LineAt, Sign, Stmt, StmtKind};
use crate::source::Span;

/// How tightly `as` binds, on the scale of `Op::binds`.
const CAST: u8 = 25;
/// How tightly `-`, `*` and `&` before a value bind.
const PREFIX: u8 = 30;
/// How tightly a dot binds.
const DOT: u8 = 40;

/// The text of a value beside something that binds as tightly as `around`.
pub fn value(one: &Expr, around: u8) -> String {
    match one {
        Expr::Int(number) => signed(number.to_string(), around),
        Expr::Float(number) => signed(format!("{number:?}"), around),
        Expr::Bool(one) => one.to_string(),
        Expr::Text(text) => literal(text),
        Expr::Bytes(bytes) => format!("b\"{}\"", bytes.escape_ascii()),
        Expr::Name(name) => name.clone(),
        Expr::Line(line) => line_at(line.as_ref()),
        Expr::Unit => "()".to_owned(),

        Expr::Borrow(inner) => prefixed("&", inner, around),
        Expr::BorrowMut(inner) => prefixed("&mut ", inner, around),
        Expr::Not(inner) => prefixed("!", inner, around),
        Expr::Deref(inner) => prefixed("*", inner, around),
        Expr::Negate(inner) => prefixed("-", inner, around),
        Expr::As { value: inner, ty } => cast(inner, ty, around),

        Expr::Cast { value: inner, ty } => cast(inner, ty, around),
        Expr::Binary { sign, left, right } => binary(*sign, left, right, around),

        Expr::Await(inner) => format!("{}.await", value(inner, DOT)),
        Expr::Try(inner) => format!("{}?", value(inner, DOT)),
        Expr::IsSome { name, value: given } => {
            format!("let Some({name}) = {}", value(given, 0))
        }
        Expr::IsLet { pattern, value: given } => format!("let {pattern} = {}", value(given, 0)),

        Expr::Leave { label, value: None } => format!("break '{label}"),
        Expr::Leave { label, value: Some(given) } => {
            bracketed(format!("break '{label} {}", value(given, 0)), 0, around)
        }
        Expr::HelpAs { helper, ty, args } => {
            format!("{}::<{ty}>({})", path(*helper), list(args))
        }

        Expr::Payload { value, variant } => payload(value, variant, around),
        Expr::Matches { value: given, pattern } => {
            format!("matches!({}, {pattern})", value(given, 0))
        }
        Expr::Return(inner) => bracketed(format!("return {}", value(inner, 0)), 0, around),
        Expr::Call { function, args } => format!("{function}({})", list(args)),
        Expr::Help { helper, args } => format!("{}({})", path(*helper), list(args)),
        Expr::Written(parts) => written(parts, around),
        Expr::Method { on, name, args } => format!("{}.{name}({})", receiver(on), list(args)),
        Expr::Field { of, name } => format!("{}.{name}", value(of, DOT)),
        _ => longer(one, around),
    }
}

/// Borrows the member selected by a type test.
fn payload(given: &Expr, variant: &str, around: u8) -> String {
    let subject = head(given);
    let read = format!("match {subject} {{ {variant}(value) => value, _ => unreachable!() }}");
    bracketed(read, 0, around)
}

/// Where a runtime stop points, as an argument to a helper in `mod crn`.
fn line_at(line: Option<&LineAt>) -> String {
    match line {
        None => String::new(),
        Some(LineAt::Same(number)) => number.to_string(),
        Some(LineAt::From(file, number)) => format!("crn::At({file:?}, {number})"),
    }
}

/// The digits of a number. A sign before them is an operator.
fn signed(digits: String, around: u8) -> String {
    match digits.starts_with('-') {
        true => bracketed(digits, PREFIX, around),
        false => digits,
    }
}

/// The text of a value that is made of several others.
fn longer(one: &Expr, around: u8) -> String {
    match one {
        Expr::Labelled { label, body, end } => {
            let mut inside = Rust::default();
            block(&mut inside, 1, body);
            if let Some(end) = end {
                inside.line(1, &value(end, 0), None);
            }
            bracketed(format!("'{label}: {{\n{}}}", inside.text), 0, around)
        }

        Expr::OrLeave { value: given, gives, ways } => {
            let good = if *gives { "Ok(value) => value" } else { "Ok(()) => {}" };
            let ways =
                ways.iter().map(|(error, way)| format!("    Err({error}) => {},\n", value(way, 0)));
            let ways = ways.collect::<String>();
            bracketed(format!("match {} {{\n    {good},\n{ways}}}", head(given)), 0, around)
        }
        Expr::Assert { condition, template, args } => assertion(condition, template, args),

        Expr::Range { from, to } => {
            let to = to.as_ref().map_or(String::new(), |to| value(to, 1));
            bracketed(format!("{}..{to}", value(from, 1)), 0, around)
        }
        Expr::Format { prints, template, args } => {
            let name = if *prints { "println" } else { "format" };
            format!("{name}!({template:?}{})", more(args))
        }

        Expr::Function { params, gives, body } => {
            let inside = indented(body).marked();
            let head = closure_head(params, gives.as_deref());
            bracketed(format!("{head} {{\n{inside}}}"), 0, around)
        }
        Expr::Closure { params, value: inner } => {
            bracketed(format!("|{}| {}", params.join(", "), value(inner, 0)), 0, around)
        }

        Expr::Choose { condition, yes, no } => {
            let no = match &**no {
                Expr::Choose { .. } => value(no, 0),
                _ => branch(no),
            };
            let (condition, yes) = (head(condition), branch(yes));
            bracketed(format!("if {condition} {yes} else {no}"), 0, around)
        }
        Expr::Block { body, value: last, at } => braced(body, (last, *at), around),
        _ => of_items(one),
    }
}

/// What one side of a choice gives. Lines have their braces already.
fn branch(one: &Expr) -> String {
    let text = value(one, 0);
    match one {
        Expr::Block { .. } if text.starts_with('{') => text,
        _ => format!("{{ {text} }}"),
    }
}

/// An assertion or an unconditional stop, with the same message in either case.
fn assertion(condition: &Expr, template: &str, args: &[Expr]) -> String {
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

/// Lines one step further in.
fn indented(body: &[Stmt]) -> Rust {
    let mut inside = Rust::default();
    block(&mut inside, 1, body);
    inside
}

/// `|params| -> gives`, before the lines of such a function.
pub fn closure_head(params: &[String], gives: Option<&str>) -> String {
    let gives = gives.map_or(String::new(), |ty| format!(" -> {ty}"));
    format!("|{}|{gives}", params.join(", "))
}

/// `value as ty`.
fn cast(inner: &Expr, ty: &str, around: u8) -> String {
    if ty == "f64" {
        let literal = match inner {
            Expr::Int(n) => Some(*n),
            Expr::Name(n) => n.strip_suffix("_i64").and_then(|s| s.parse().ok()),
            _ => None,
        };
        if let Some(n) = literal {
            return signed(format!("{n}_f64"), around);
        }
    }
    bracketed(format!("{} as {ty}", value(inner, CAST)), CAST, around)
}

/// Values behind another one.
fn more(args: &[Expr]) -> String {
    args.iter().map(|arg| format!(", {}", value(arg, 0))).collect()
}

/// The value before a sign. Rust would read the `<` behind a type as the start of its brackets.
fn before(left: &Expr, sign: Sign) -> String {
    match left {
        Expr::Cast { .. } if matches!(sign, Sign::Comparison(_)) => format!("({})", value(left, 0)),
        _ => value(left, closer(sign)),
    }
}

/// The value behind a sign.
fn after(right: &Expr, sign: Sign) -> String {
    value(right, sign.binds() + 1)
}

/// How tightly the value before a sign has to bind. Comparisons cannot follow each other.
fn closer(sign: Sign) -> u8 {
    match sign {
        Sign::Comparison(_) => sign.binds() + 1,
        _ => sign.binds(),
    }
}

/// A sign and the value behind it.
fn prefixed(sign: &str, inner: &Expr, around: u8) -> String {
    // What stands behind the bars of a function goes on to the end by itself.
    if around == 0 && matches!(inner, Expr::Closure { .. } | Expr::Function { .. }) {
        return format!("{sign}{}", value(inner, 0));
    }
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

/// Lines and the value behind them, in braces. A list that is collected in one line needs none.
fn braced(body: &[Stmt], (last, at): (&Expr, Option<Span>), around: u8) -> String {
    if matches!(last, Expr::Unit) && !body.is_empty() {
        return bracketed(format!("{{\n{}}}", indented(body).marked()), 0, around);
    }
    let span = at.unwrap_or_default();
    let last = Stmt { kind: StmtKind::Last(last.clone()), span };
    let inside = indented(&[body, &[last]].concat());

    let is_list = matches!(body, [Stmt { kind: StmtKind::Collect { .. }, .. }]);
    match is_list && inside.origins.len() == 1 {
        true => inside.text.trim().to_owned(),
        false => bracketed(format!("{{\n{}}}", inside.marked()), 0, around),
    }
}

/// Values with commas between them. The line of a file that nobody keeps is none of them.
pub fn list(all: &[Expr]) -> String {
    let all = all.iter().filter(|one| !matches!(one, Expr::Line(None)));
    all.map(|one| value(one, 0)).collect::<Vec<_>>().join(", ")
}

/// `text`, with brackets when what is around it binds tighter than it does.
fn bracketed(text: String, binds: u8, around: u8) -> String {
    if binds < around {
        format!("({text})")
    } else {
        text
    }
}

/// A text as Rust writes it. One with backslashes is easier to read when they mean themselves.
fn literal(text: &str) -> String {
    let is_plain = format!("{text:?}") == format!("\"{}\"", text.replace('\\', "\\\\"));
    match is_plain && text.contains('\\') {
        true => format!("r\"{text}\""),
        false => format!("{text:?}"),
    }
}

/// Two values with a sign between them. A comparison looks at both by itself.
fn binary(sign: Sign, left: &Expr, right: &Expr, around: u8) -> String {
    let (left, right) = match (sign, left, right) {
        (Sign::Comparison(_), Expr::Borrow(left), Expr::Borrow(right)) => (&**left, &**right),
        _ => (left, right),
    };

    let text = format!("{} {} {}", before(left, sign), sign.text(), after(right, sign));
    bracketed(text, sign.binds(), around)
}
