//! Callback parameters passed along by name or used as data.

use crate::syntax::tree;

/// Whether a parameter occurs as data rather than the callee or a forwarded argument.
pub(super) fn stored_by(lines: &[tree::Stmt], name: &str) -> bool {
    lines.iter().any(|line| {
        if let tree::StmtKind::Assign { value, .. } = &line.kind {
            if matches!(&value.kind, tree::ExprKind::Name(one) if one == name) {
                return false;
            }
        }
        let kept = line.values().into_iter().any(|value| as_data(value, name));
        kept || line.blocks().into_iter().any(|block| stored_by(block, name))
    })
}

/// A name used outside the callee position and ordinary forwarding.
fn as_data(value: &tree::Expr, name: &str) -> bool {
    match &value.kind {
        tree::ExprKind::Name(one) => one == name,

        tree::ExprKind::Call { args, callee } => {
            let method = matches!(callee.kind, tree::ExprKind::Attribute { .. });
            args.iter().any(|arg| {
                (method || !matches!(arg.value.kind, tree::ExprKind::Name(_)))
                    && as_data(&arg.value, name)
            })
        }
        _ => value.children().into_iter().any(|one| as_data(one, name)),
    }
}
