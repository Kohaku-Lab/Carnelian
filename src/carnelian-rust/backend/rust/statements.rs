//! The lines of a function.

use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::lower::forms::{Expr, Stmt, StmtKind};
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
        StmtKind::For { pattern, source, body } => {
            (format!("for {pattern} in {} {{", value(source, 0)), body)
        }

        StmtKind::While { condition: Some(condition), body } => {
            (format!("while {} {{", value(condition, 0)), body)
        }
        StmtKind::While { condition: None, body } => ("loop {".to_owned(), body),
        StmtKind::LetSome { name, value: given, otherwise } => {
            out.line(deep, &format!("let Some({name}) = {} else {{", value(given, 0)), origin);
            block(out, deep + 1, otherwise);
            return out.line(deep, "};", origin);
        }
        StmtKind::RustInText(text) => return out.line(0, text, origin),
        _ => return out.line(deep, &simple(&line.kind), origin),
    };

    out.line(deep, &head, origin);
    block(out, deep + 1, body);
    out.line(deep, "}", origin);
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

/// The text of a line that has no others inside it.
fn simple(line: &StmtKind) -> String {
    match line {
        StmtKind::Return(None) => "return;".to_owned(),
        StmtKind::Return(Some(given)) => format!("return {};", value(given, 0)),
        StmtKind::Break => "break;".to_owned(),
        StmtKind::Continue => "continue;".to_owned(),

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
        StmtKind::LetSome { .. } => String::new(),
    }
}
