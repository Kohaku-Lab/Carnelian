//! The lines of a function.

use crate::backend::rust::text::Rust;
use crate::backend::rust::values::{closure_head, value};
use crate::lower::forms::{Arm, Expr, Stmt, StmtKind};
use crate::source::Span;

/// Writes lines that stand `deep` steps from the left edge.
pub fn block(out: &mut Rust, deep: usize, lines: &[Stmt]) {
    for line in lines {
        statement(out, deep, line);
    }
}

/// Writes a line, and those inside it.
fn statement(out: &mut Rust, deep: usize, line: &Stmt) {
    let origin = Some(line.span);

    let (head, body) = match &line.kind {
        StmtKind::If { condition, body, otherwise } => {
            return branches(out, deep, condition, body, otherwise, line.span);
        }
        StmtKind::For { label, pattern, source, body } => {
            (format!("{}for {pattern} in {} {{", named(label), value(source, 0)), body)
        }

        StmtKind::While { label, condition: Some(condition), body } => {
            (format!("{}while {} {{", named(label), value(condition, 0)), body)
        }
        StmtKind::While { label, condition: None, body } => {
            (format!("{}loop {{", named(label)), body)
        }

        StmtKind::Let { mutable, name, ty, value: Some(Expr::Labelled { label, body, end }) } => {
            let word = if *mutable { "let mut" } else { "let" };
            let ty = ty.as_ref().map_or(String::new(), |ty| format!(": {ty}"));
            out.line(deep, &format!("{word} {name}{ty} = '{label}: {{"), origin);
            block(out, deep + 1, body);
            if let Some(end) = end {
                out.line(deep + 1, &value(end, 0), origin);
            }
            return out.line(deep, "};", origin);
        }

        StmtKind::Let { name, value: Some(Expr::Function { params, gives, body }), .. } => {
            let head = closure_head(params, gives.as_deref());
            out.line(deep, &format!("let {name} = {head} {{"), origin);
            block(out, deep + 1, body);
            return out.line(deep, "};", origin);
        }
        StmtKind::LetSome { name, value: given, otherwise } => {
            out.line(deep, &format!("let Some({name}) = {} else {{", value(given, 0)), origin);
            block(out, deep + 1, otherwise);
            return out.line(deep, "};", origin);
        }

        StmtKind::Match { takes, subject, arms } => {
            return matched(out, deep, takes.as_deref(), subject, arms, line.span);
        }
        StmtKind::RustInText(text) => return out.line(0, text, origin),
        _ => return out.line(deep, &simple(&line.kind), origin),
    };

    out.line(deep, &head, origin);
    block(out, deep + 1, body);
    out.line(deep, "}", origin);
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
    out.line(deep, &format!("if {} {{", value(condition, 0)), origin);
    block(out, deep + 1, body);

    let mut rest = otherwise;
    while let [Stmt { kind: StmtKind::If { condition, body, otherwise }, span }] = rest {
        out.line(deep, &format!("}} else if {} {{", value(condition, 0)), Some(*span));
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
    subject: &Expr,
    arms: &[Arm],
    span: Span,
) {
    let origin = Some(span);
    let subject = value(subject, 0);
    out.line(deep, &format!("{}match {subject} {{", takes.unwrap_or("")), origin);

    for arm in arms {
        let guard = arm.guard.as_ref().map(|guard| format!(" if {}", value(guard, 0)));
        let head = format!("{}{} =>", arm.pattern, guard.unwrap_or_default());

        match &arm.body[..] {
            [] => out.line(deep + 1, &format!("{head} {{}}"), origin),
            [Stmt { kind: StmtKind::Last(last), span }] => {
                out.line(deep + 1, &format!("{head} {},", value(last, 0)), Some(*span));
            }
            body => {
                out.line(deep + 1, &format!("{head} {{"), origin);
                block(out, deep + 2, body);
                out.line(deep + 1, "}", origin);
            }
        }
    }

    out.line(deep, if takes.is_some() { "};" } else { "}" }, origin);
}

/// The text of a line that has no others inside it.
fn simple(line: &StmtKind) -> String {
    match line {
        StmtKind::Return(None) => "return;".to_owned(),
        StmtKind::Return(Some(given)) => format!("return {};", value(given, 0)),
        StmtKind::Break => "break;".to_owned(),
        StmtKind::Continue => "continue;".to_owned(),
        StmtKind::ContinueAt(label) => format!("continue '{label};"),
        StmtKind::OneOf { name, cases, is_read } => {
            let mark = if *is_read { "" } else { "#[allow(dead_code)]\n" };
            let cases = cases.iter().map(|(case, ty)| format!("    {case}({ty}),\n"));
            format!("{mark}enum {name} {{\n{}}}", cases.collect::<String>())
        }

        StmtKind::Rust(text) | StmtKind::RustInText(text) => text.clone(),
        StmtKind::Last(last) => value(last, 0),
        StmtKind::Value(alone) => format!("{};", value(alone, 0)),
        StmtKind::Unused(alone) => format!("let _ = {};", value(alone, 0)),

        StmtKind::Let { mutable, name, ty, value: given } => {
            let word = if *mutable { "let mut" } else { "let" };
            let ty = ty.as_ref().map_or(String::new(), |ty| format!(": {ty}"));

            match given {
                Some(given) => format!("{word} {name}{ty} = {};", value(given, 0)),
                None => format!("{word} {name}{ty};"),
            }
        }
        StmtKind::Assign { place, value: given } => {
            format!("{} = {};", value(place, 0), value(given, 0))
        }
        StmtKind::If { .. } | StmtKind::For { .. } | StmtKind::While { .. } => String::new(),
        StmtKind::LetSome { .. } | StmtKind::Match { .. } => String::new(),
    }
}
