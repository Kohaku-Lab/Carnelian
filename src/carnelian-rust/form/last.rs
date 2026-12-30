//! What a function gives at its end stands there by itself, without the word `return`.

use crate::form::inline::holds;
use crate::form::rust::{Stmt, StmtKind};

/// Leaves the word out where nothing comes behind it.
pub fn last(lines: &mut Vec<Stmt>) {
    let Some(end) = lines.last_mut() else { return };
    match &mut end.kind {
        StmtKind::Return(None) => {
            lines.pop();
        }

        // What it keeps open would last longer than the variables here.
        StmtKind::Return(Some(value)) if !holds(value) => {
            end.kind = StmtKind::Last(value.clone());
        }
        StmtKind::If { body, otherwise, .. } if !otherwise.is_empty() => {
            last(body);
            last(otherwise);
        }
        _ => {}
    }
}
