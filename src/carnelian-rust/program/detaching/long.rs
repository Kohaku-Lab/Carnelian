//! What takes long enough that others of Python should run meanwhile.

use crate::program::{Expr, ExprKind, Stmt, StmtKind};
use crate::types::builtins;

/// Whether a line does something again and again.
pub fn is_long(line: &Stmt) -> bool {
    matches!(line.kind, StmtKind::For { .. } | StmtKind::While { .. })
}

/// Whether a value takes long by itself, without what is inside of it.
pub fn is_slow(value: &Expr) -> bool {
    use builtins::Function::{ReadBytes, ReadText, Sum, WriteBytes, WriteText};

    match &value.kind {
        ExprKind::Builtin { function, .. } => {
            matches!(function, ReadBytes | ReadText | Sum | WriteBytes | WriteText)
        }
        ExprKind::Comprehension(_) | ExprKind::DictComprehension(_) => true,
        ExprKind::SetComprehension(_) | ExprKind::Test(_) => true,
        ExprKind::Sort(_) | ExprKind::Sorted(_) | ExprKind::Best(_) | ExprKind::Rust(_) => true,
        _ => false,
    }
}
