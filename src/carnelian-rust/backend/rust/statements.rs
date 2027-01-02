//! The lines of a function.

use crate::backend::rust::text::Rust;
use crate::backend::rust::values::{closure_head, head, of_nothing, value};
use crate::form::rust::Expr::{Block, Unit};
use crate::form::rust::{Arm, Expr, Stmt, StmtKind};
use crate::layout::{allow_type, is_lower_type};
use crate::source::Span;

/// The most characters in a line with an iterator that is collected.
const WIDTH: usize = 100;

/// Writes lines that stand `deep` steps from the left edge.
pub fn block(out: &mut Rust, deep: usize, lines: &[Stmt]) {
    let mut lines = lines.iter().peekable();
    while let Some(line) = lines.next() {
        match collected(line, lines.peek().copied()) {
            Some((text, is_given, span)) if 4 * deep + text.chars().count() <= WIDTH => {
                out.line(deep, &text, Some(span));
                lines.next_if(|_| is_given);
            }

            _ => match &line.kind {
                StmtKind::Collect { lines, .. } => {
                    let turns = lines.iter().map(|turn| Stmt { span: line.span, ..turn.clone() });
                    turns.for_each(|turn| statement(out, deep, &turn));
                }
                _ => statement(out, deep, line),
            },
        }
    }
}

/// The one line that collects something, whether the `next` line gives it so that it needs no name, and where it
/// comes from.
fn collected(line: &Stmt, next: Option<&Stmt>) -> Option<(String, bool, Span)> {
    let StmtKind::Collect { mutable, name, ty, items, is_known, lines } = &line.kind else {
        return None;
    };

    let typed = with_type(items, ty);
    let given = next.and_then(|next| {
        let items = if *is_known { items } else { &typed };
        given_at_once(&next.kind, name, items.clone())
    });
    let is_given = given.is_some();
    let text = simple(&given.unwrap_or_else(|| StmtKind::Let {
        mutable: *mutable,
        name: name.clone(),
        ty: None,
        value: Some(typed),
    }));

    let span = lines.first().map_or(line.span, |first| first.span);
    (!text.contains('\n')).then_some((text, is_given, span))
}

/// The line that gives `name`, with the value itself in the place of its name.
fn given_at_once(line: &StmtKind, name: &str, items: Expr) -> Option<StmtKind> {
    let is_it = |one: &Expr| matches!(one, Expr::Name(one) if one == name);
    let of_value = |given: &Expr| match given {
        one if is_it(one) => Some(items),
        Expr::Call { function, args } if function == "Ok" && args.iter().all(is_it) => {
            Some(Expr::call("Ok", items))
        }
        _ => None,
    };

    match line {
        StmtKind::Return(Some(given)) => of_value(given).map(Some).map(StmtKind::Return),
        StmtKind::Last(given) => of_value(given).map(StmtKind::Last),
        _ => None,
    }
}

/// `items.collect::<ty>()`, where nothing else says what it is.
fn with_type(items: &Expr, ty: &str) -> Expr {
    match items {
        Expr::Method { on, name, args } if name == "collect" => {
            on.clone().method(&format!("collect::<{ty}>"), args.clone())
        }
        items => items.clone(),
    }
}

/// Writes a line, and those inside it.
fn statement(out: &mut Rust, deep: usize, line: &Stmt) {
    let origin = Some(line.span);
    let (head, body) = match &line.kind {
        StmtKind::If { condition, body, otherwise } => {
            return branches(out, deep, condition, body, otherwise, line.span);
        }
        StmtKind::For { label, pattern, source, body, .. } => {
            (format!("{}for {pattern} in {} {{", named(label), head(source)), body)
        }

        StmtKind::While { label, condition: Some(condition), body } => {
            (format!("{}while {} {{", named(label), head(condition)), body)
        }
        StmtKind::While { label, condition: None, body } => {
            (format!("{}loop {{", named(label)), body)
        }

        StmtKind::Let { mutable, name, ty, value: Some(Expr::Labelled { label, body, end }) } => {
            let start = declared(*mutable, name, ty.as_deref(), None);
            let head = format!("{} = '{label}: {{", start.trim_end_matches(';'));
            return ending(out, deep, (&head, body, end.as_deref()), line.span);
        }

        StmtKind::Value(Block { body, value, .. }) if matches!(**value, Unit) => ("{".into(), body),
        StmtKind::Value(Expr::Labelled { label, body, end: None }) => {
            (format!("'{label}: {{"), body)
        }

        StmtKind::Let { name, value: Some(Expr::Function { params, gives, body }), .. } => {
            let head = format!("let {name} = {} {{", closure_head(params, gives.as_deref()));
            return out.in_scope(name.trim_start_matches("r#"), |out| {
                ending(out, deep, (&head, body, None), line.span);
            });
        }
        StmtKind::LetSome { name, value: given, otherwise } => {
            let head = format!("let Some({name}) = {} else {{", head(given));
            return ending(out, deep, (&head, otherwise, None), line.span);
        }

        StmtKind::Match { takes, subject, arms, at } => {
            let subject = (subject, at.unwrap_or(line.span));
            return matched(out, deep, takes.as_deref(), subject, arms, line.span);
        }
        StmtKind::Rust(text) => return out.verbatim_line(deep, text, origin),
        StmtKind::RustInText(text) => return out.verbatim_line(0, text, origin),
        _ => return out.line(deep, &simple(&line.kind), origin),
    };

    out.line(deep, &head, origin);
    block(out, deep + 1, body);
    out.line(deep, "}", origin);
}

/// Writes a `let` with lines in it: how it begins, the lines, and the value behind them.
fn ending(out: &mut Rust, deep: usize, one: (&str, &[Stmt], Option<&Expr>), span: Span) {
    let ((head, body, end), origin) = (one, Some(span));
    out.line(deep, head, origin);
    block(out, deep + 1, body);

    if let Some(end) = end {
        out.line(deep + 1, &value(end, 0), origin);
    }
    out.line(deep, "};", origin);
}

/// The name of a loop, before it.
fn named(label: &Option<String>) -> String {
    label.as_ref().map_or(String::new(), |label| format!("'{label}: "))
}

/// Writes an `if`. One that is all there is behind `else` stands on the same line as that.
fn branches(
    out: &mut Rust,
    deep: usize,
    condition: &Expr,
    body: &[Stmt],
    otherwise: &[Stmt],
    span: Span,
) {
    let origin = Some(span);
    out.line(deep, &format!("if {} {{", head(condition)), origin);
    block(out, deep + 1, body);

    let mut rest = otherwise;
    while let [Stmt { kind: StmtKind::If { condition, body, otherwise }, span }] = rest {
        out.line(deep, &format!("}} else if {} {{", head(condition)), Some(*span));
        block(out, deep + 1, body);
        rest = otherwise;
    }

    if !rest.is_empty() {
        out.line(deep, "} else {", origin);
        block(out, deep + 1, rest);
    }
    out.line(deep, "}", origin);
}

/// Writes a `match`, behind what takes its value.
fn matched(
    out: &mut Rust,
    deep: usize,
    takes: Option<&str>,
    (subject, at): (&Expr, Span),
    arms: &[Arm],
    span: Span,
) {
    let origin = Some(span);
    let subject = head(subject);
    out.line(deep, &format!("{}match {subject} {{", takes.unwrap_or("")), Some(at));

    arms.iter().for_each(|one| arm(out, deep + 1, one, span));
    out.line(deep, if takes.is_some() { "};" } else { "}" }, origin);
}

/// Writes `pattern if guard => { body }`. One short line needs no braces.
fn arm(out: &mut Rust, deep: usize, one: &Arm, span: Span) {
    let guard = one.guard.as_ref().map(|guard| format!(" if {}", value(guard, 0)));
    let head = format!("{}{} =>", one.pattern, guard.unwrap_or_default());

    if let [Stmt { kind, span }] = &one.body[..] {
        if let Some(text) = alone(kind).map(|text| format!("{head} {text},")) {
            let fits = 4 * deep + text.chars().count() <= WIDTH && !text.contains('\n');
            if fits || matches!(kind, StmtKind::Last(_)) {
                return out.line(deep, &text, Some(*span));
            }
        }
    }
    if one.body.is_empty() {
        return out.line(deep, &format!("{head} {{}}"), Some(span));
    }

    out.line(deep, &format!("{head} {{"), Some(span));
    block(out, deep + 1, &one.body);
    out.line(deep, "}", Some(span));
}

/// The declaration of a type that is one of several.
fn one_of(name: &str, cases: &[(String, String)], is_read: bool) -> String {
    let mark = if is_read { "" } else { "#[allow(dead_code)]\n" };
    let other = cases.iter().map(|(case, _)| case.as_str()).find(|case| is_lower_type(case));
    let allow = allow_type(other.unwrap_or(name));

    let cases = cases.iter().map(|(case, ty)| format!("    {case}({ty}),\n"));
    format!("{mark}{allow}enum {name} {{\n{}}}", cases.collect::<String>())
}

/// The text of a line that has no others inside it.
fn simple(line: &StmtKind) -> String {
    match line {
        StmtKind::Return(None) => "return;".to_owned(),
        StmtKind::Return(Some(given)) => format!("return {};", value(given, 0)),
        StmtKind::Break => "break;".to_owned(),
        StmtKind::Continue => "continue;".to_owned(),
        StmtKind::ContinueAt(label) => format!("continue '{label};"),
        StmtKind::OneOf { name, cases, is_read } => one_of(name, cases, *is_read),

        StmtKind::Rust(text) | StmtKind::RustInText(text) => text.clone(),
        StmtKind::Last(last) => value(last, 0),
        StmtKind::Value(alone) => format!("{};", value(alone, 0)),
        StmtKind::Unused(alone) => format!("let _ = {};", value(alone, 0)),

        StmtKind::Let { mutable, name, ty, value: given } => {
            declared(*mutable, name, ty.as_deref(), given.as_ref())
        }

        StmtKind::LetList { parts, list, mutable, location } => {
            let borrow = if *mutable { "&mut " } else { "&" };
            let count = parts.len();
            let pattern = parts.join(", ");
            let one = format!("{location}there is 1 item for {count} names");
            let many = format!("{location}there are {{}} items for {count} names");
            format!("let [{pattern}] = {borrow}{list}[..] else {{ match {list}.len() {{ 1 => panic!({one:?}), n => panic!({many:?}, n) }} }};")
        }

        StmtKind::Assign { place, value: given } => {
            format!("{} = {};", value(place, 0), value(given, 0))
        }
        StmtKind::Compute { place, sign, value: given } => {
            format!("{} {}= {};", value(place, 0), sign.text(), value(given, 0))
        }
        StmtKind::If { .. } | StmtKind::For { .. } | StmtKind::While { .. } => String::new(),
        StmtKind::LetSome { .. } | StmtKind::Match { .. } | StmtKind::Collect { .. } => {
            String::new()
        }
    }
}

/// `let name: ty = value;`. The type of something empty stands behind the name.
fn declared(mutable: bool, name: &str, ty: Option<&str>, given: Option<&Expr>) -> String {
    let word = if mutable { "let mut" } else { "let" };
    if let (None, Some((ty, given))) = (ty, given.and_then(of_nothing)) {
        return format!("{word} {name}: {ty} = {given};");
    }

    let ty = ty.map_or(String::new(), |ty| format!(": {ty}"));
    match given {
        Some(given) => format!("{word} {name}{ty} = {};", value(given, 0)),
        None => format!("{word} {name}{ty};"),
    }
}

/// The text of a line that needs no braces as the only one of an arm.
fn alone(line: &StmtKind) -> Option<String> {
    match line {
        StmtKind::Last(last) => Some(value(last, 0)),
        StmtKind::Return(_) | StmtKind::Break | StmtKind::Continue | StmtKind::ContinueAt(_) => {
            Some(simple(line).trim_end_matches(';').to_owned())
        }
        StmtKind::Assign { .. } | StmtKind::Compute { .. } => {
            Some(simple(line).trim_end_matches(';').to_owned())
        }
        _ => None,
    }
}
