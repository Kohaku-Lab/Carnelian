//! The lines of a function.

use crate::backend::rust::values::value;
use crate::lower::forms::{Stmt, StmtKind};

/// The text of a line.
pub fn statement(line: &Stmt) -> String {
    match &line.kind {
        StmtKind::Return(None) => "return;".to_owned(),
        StmtKind::Return(Some(given)) => format!("return {};", value(given)),
        StmtKind::Last(last) => value(last),
        StmtKind::Value(alone) => format!("{};", value(alone)),
    }
}
