//! A way out of the innermost loop needs no label. Rust asks for one only past a loop or a block that has one.

use std::collections::HashSet;

use crate::form::rust::{Expr, Stmt, StmtKind};

/// Leaves out every label that nobody needs.
pub fn labels(lines: &mut [Stmt]) {
    leave_out(lines, None, &mut HashSet::new());
}

/// The same for lines right inside of the loop `around`. Gives the labels that are still said.
fn leave_out(lines: &mut [Stmt], around: Option<&str>, said: &mut HashSet<String>) {
    for line in lines {
        match &line.kind {
            StmtKind::Value(Expr::Leave { label, value: None }) if around == Some(label) => {
                line.kind = StmtKind::Break;
            }

            StmtKind::ContinueAt(label) if around == Some(label) => line.kind = StmtKind::Continue,
            StmtKind::ContinueAt(label) => {
                said.insert(label.clone());
            }
            _ => {}
        }

        line.kind.values_mut().into_iter().for_each(|value| inside(value, around, said));
        match &mut line.kind {
            StmtKind::While { label, body, .. } | StmtKind::For { label, body, .. } => {
                leave_out(body, label.as_deref(), said);
                if label.as_ref().is_some_and(|label| !said.contains(label)) {
                    *label = None;
                }
            }

            kind => {
                kind.blocks_mut().into_iter().for_each(|below| leave_out(below, around, said));
            }
        }
    }
}

/// The lines in a value.
fn inside(value: &mut Expr, around: Option<&str>, said: &mut HashSet<String>) {
    if let Expr::Leave { label, .. } = value {
        said.insert(label.clone());
    }

    let around = around.filter(|_| !matches!(value, Expr::Labelled { .. } | Expr::Function { .. }));
    if let Some(lines) = value.lines_mut() {
        leave_out(lines, around, said);
    }
    value.all_parts_mut().into_iter().for_each(|part| inside(part, around, said));
}
