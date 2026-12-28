//! The lines of a function.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Stmt, StmtKind};
use crate::program::{self, ExprKind, VarId};

impl Lowerer<'_> {
    /// The lines of a function, up to the first that ends it.
    pub fn body(&mut self, lines: &[program::Stmt]) -> Vec<Stmt> {
        let reached = match lines.iter().position(program::Stmt::ends_block) {
            Some(end) => &lines[..=end],
            None => lines,
        };

        let mut body = Vec::new();
        for line in reached {
            let made = self.statement(line);
            body.extend(made.into_iter().map(|kind| Stmt { kind, span: line.span }));
        }

        end_without_return(&mut body);
        body
    }

    /// The lines of Rust for one line.
    fn statement(&mut self, line: &program::Stmt) -> Vec<StmtKind> {
        match &line.kind {
            program::StmtKind::Pass => vec![],
            program::StmtKind::Value(value) => vec![self.alone(value)],
            program::StmtKind::Set { var, value, is_first } => self.set(*var, value, *is_first),
            program::StmtKind::Return(None) => vec![StmtKind::Return(None)],
            program::StmtKind::Return(Some(value)) => self.returned(value),
        }
    }

    /// A value nobody takes.
    fn alone(&mut self, value: &program::Expr) -> StmtKind {
        let made = self.plain(value);

        match value.kind {
            ExprKind::Call { .. } | ExprKind::Sort(_) => StmtKind::Value(made),
            _ => StmtKind::Unused(made),
        }
    }

    /// `return value`.
    fn returned(&mut self, value: &program::Expr) -> Vec<StmtKind> {
        if let ExprKind::Comprehension(made) = &value.kind {
            let out = self.plan.free("out");
            let mut lines = self.build(made, &out, false);
            lines.push(StmtKind::Return(Some(Expr::Name(out))));
            return lines;
        }

        vec![StmtKind::Return(Some(self.moved(value)))]
    }

    /// `var = value`.
    fn set(&mut self, var: VarId, value: &program::Expr, is_first: bool) -> Vec<StmtKind> {
        let name = self.plan.rust(var);

        // A new list is built under its own name.
        if let ExprKind::Comprehension(made) = &value.kind {
            if is_first && !self.plan.says(value, &name) {
                return self.build(made, &name, self.plan.is_view(var));
            }
        }

        let value = self.owned(value);
        let mutable = self.plan.changes(var);
        vec![match is_first {
            true => StmtKind::Let { mutable, name, value },
            false => StmtKind::Assign { name, value },
        }]
    }
}

/// Writes a `return` on the last line the way Rust does: as the value of the block.
fn end_without_return(body: &mut Vec<Stmt>) {
    let Some(Stmt { kind: StmtKind::Return(value), span }) = body.last().cloned() else {
        return;
    };

    body.pop();
    match value {
        Some(Expr::Block { body: lines, value }) => {
            body.extend(lines);
            body.push(Stmt { kind: StmtKind::Last(*value), span });
        }
        Some(value) => body.push(Stmt { kind: StmtKind::Last(value), span }),
        None => {}
    }
}
