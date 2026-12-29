//! Going through lines to change values in them.

use crate::check::declarations::shaped::inherit::is_super;
use crate::syntax::tree::{visit_stmt, Expr, ExprKind, Stmt, StmtKind, VisitMut};

/// Calls `change` with every value in these lines and in the blocks below them, the outer ones first.
pub fn rewritten(lines: &mut [Stmt], change: &mut dyn FnMut(&mut Expr)) {
    /// Adapts an expression closure to `VisitMut`.
    struct Apply<'a>(&'a mut dyn FnMut(&mut Expr));

    impl VisitMut for Apply<'_> {
        fn expr(&mut self, expr: &mut Expr) {
            (self.0)(expr);
        }
    }

    let mut apply = Apply(change);
    lines.iter_mut().for_each(|line| visit_stmt(line, &mut apply));
}

/// The names of the methods that these lines call by `super()`.
pub fn uses_super(lines: &[Stmt]) -> Vec<String> {
    let mut found = Vec::new();

    for line in lines {
        for value in line.values() {
            value.walk(&mut |one| match &one.kind {
                ExprKind::Attribute { of, name } if is_super(of) => found.push(name.text.clone()),
                _ => {}
            });
        }
        line.blocks().into_iter().for_each(|block| found.extend(uses_super(block)));
        if let StmtKind::Function(one) = &line.kind {
            found.extend(uses_super(&one.body));
        }
    }

    found
}
