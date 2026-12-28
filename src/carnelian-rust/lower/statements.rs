//! The lines of a function.

use crate::lower::declarations::{Local, Lowerer};
use crate::lower::forms::{Expr, Stmt, StmtKind};
use crate::lower::names::name;
use crate::lower::values::Rep;
use crate::program::{self, ExprKind};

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
            program::StmtKind::Assign { name, value } => self.assign(name, value),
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

    /// `target = value`.
    fn assign(&mut self, target: &str, value: &program::Expr) -> Vec<StmtKind> {
        let is_view = self.plan.holds_references(target);
        let is_first = self.declared.insert(target.to_owned());
        let rust = name(target);

        let lines = match &value.kind {
            // A new list is built under its own name.
            ExprKind::Comprehension(made) if is_first && self.is_unused(target, value) => {
                self.build(made, &rust, is_view)
            }

            _ => {
                let (name, value) = (rust.clone(), self.owned(value));
                let mutable = self.plan.changes(target);
                vec![match is_first {
                    true => StmtKind::Let { mutable, name, value },
                    false => StmtKind::Assign { name, value },
                }]
            }
        };

        let rep = if value.ty.is_plain() { Rep::Plain } else { Rep::Place };
        self.locals.insert(target.to_owned(), Local { name: rust, rep, is_view });
        lines
    }

    /// Whether `target` means nothing yet, and `value` does not say it.
    fn is_unused(&self, target: &str, value: &program::Expr) -> bool {
        !self.plan.is_param(target) && !value.names().contains(target)
    }
}

/// Writes a `return` on the last line the way Rust does: as the value of the block.
fn end_without_return(body: &mut Vec<Stmt>) {
    let Some(Stmt { kind: StmtKind::Return(value), span }) = body.last().cloned() else {
        return;
    };

    body.pop();
    if let Some(value) = value {
        body.push(Stmt { kind: StmtKind::Last(value), span });
    }
}
