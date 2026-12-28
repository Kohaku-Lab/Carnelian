//! Blocks and the lines in them.

use crate::syntax::tree::{Stmt, StmtKind};
use crate::syntax::writer::values::value;

/// Lines that stand `deep` steps from the left edge.
pub fn block(lines: &[Stmt], deep: usize) -> String {
    let space = "    ".repeat(deep);
    lines.iter().map(|line| format!("{space}{}\n", statement(line))).collect()
}

/// One line, without its indentation.
fn statement(line: &Stmt) -> String {
    match &line.kind {
        StmtKind::Pass => "pass".to_owned(),
        StmtKind::Return(None) => "return".to_owned(),
        StmtKind::Return(Some(given)) => format!("return {}", value(given, 0)),
        StmtKind::Value(alone) => value(alone, 0),
    }
}
