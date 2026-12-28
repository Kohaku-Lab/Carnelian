//! The lines of a function.

use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::lower::forms::{Stmt, StmtKind};

/// Writes lines that stand `deep` steps from the left edge.
pub fn block(out: &mut Rust, deep: usize, lines: &[Stmt]) {
    for line in lines {
        statement(out, deep, line);
    }
}

/// Writes a line, and those inside it.
fn statement(out: &mut Rust, deep: usize, line: &Stmt) {
    let origin = Some(line.span);

    let text = match &line.kind {
        StmtKind::Return(None) => "return;".to_owned(),
        StmtKind::Return(Some(given)) => format!("return {};", value(given, 0)),
        StmtKind::Last(last) => value(last, 0),
        StmtKind::Value(alone) => format!("{};", value(alone, 0)),
        StmtKind::Unused(alone) => format!("let _ = {};", value(alone, 0)),

        StmtKind::Let { mutable, name, value: given } => {
            let word = if *mutable { "let mut" } else { "let" };
            format!("{word} {name} = {};", value(given, 0))
        }
        StmtKind::Assign { name, value: given } => format!("{name} = {};", value(given, 0)),

        StmtKind::For { pattern, source, body } => {
            out.line(deep, &format!("for {pattern} in {} {{", value(source, 0)), origin);
            block(out, deep + 1, body);
            "}".to_owned()
        }
        StmtKind::If { condition, body } => {
            out.line(deep, &format!("if {} {{", value(condition, 0)), origin);
            block(out, deep + 1, body);
            "}".to_owned()
        }
    };

    out.line(deep, &text, origin);
}
