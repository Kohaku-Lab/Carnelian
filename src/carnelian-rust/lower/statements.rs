//! The lines of a function.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Stmt, StmtKind};
use crate::program::{self, ExprKind, VarId};
use crate::types::Type;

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

        // A function that may fail says at its end that it did not.
        let ends = lines.iter().any(program::Stmt::ends_block);
        if let (false, Some(last)) = (ends, lines.last()) {
            if self.raises.is_some() {
                let kind = StmtKind::Return(Some(self.well(Expr::Unit)));
                body.push(Stmt { kind, span: last.span });
            }
        }

        end_without_return(&mut body);
        body
    }

    /// The lines of Rust for one line.
    fn statement(&mut self, line: &program::Stmt) -> Vec<StmtKind> {
        match &line.kind {
            program::StmtKind::Pass => vec![],
            program::StmtKind::Value(value) => self.alone(value),
            program::StmtKind::Set { var, value, is_first } => self.set(*var, value, *is_first),
            program::StmtKind::Raise(error) => {
                vec![StmtKind::Return(Some(self.failed(error)))]
            }

            program::StmtKind::Return(None) if self.raises.is_some() => {
                vec![StmtKind::Return(Some(self.well(Expr::Unit)))]
            }
            program::StmtKind::Return(None) => vec![StmtKind::Return(None)],
            program::StmtKind::Return(Some(value)) => self.returned(value),
        }
    }

    /// A value nobody takes.
    fn alone(&mut self, value: &program::Expr) -> Vec<StmtKind> {
        let made = self.plain(value);

        match (made, &value.ty) {
            // Lines that give nothing stand by themselves.
            (Expr::Block { body, value }, Type::None) => {
                let mut lines: Vec<StmtKind> = body.into_iter().map(|line| line.kind).collect();
                if !matches!(&*value, Expr::Unit) {
                    lines.push(StmtKind::Value(*value));
                }
                lines
            }

            (made @ (Expr::Call { .. } | Expr::Method { .. } | Expr::Help { .. }), Type::None) => {
                vec![StmtKind::Value(made)]
            }
            (made @ (Expr::Try(_) | Expr::Call { .. }), _) => vec![StmtKind::Value(made)],
            (made, _) => vec![StmtKind::Unused(made)],
        }
    }

    /// `return value`.
    fn returned(&mut self, value: &program::Expr) -> Vec<StmtKind> {
        let (mut lines, value) = match &value.kind {
            ExprKind::Comprehension(made) => {
                let out = self.plan.free("out");
                (self.build(made, &out, false), Expr::Name(out))
            }
            _ => match self.moved(value) {
                Expr::Block { body, value } => {
                    (body.into_iter().map(|line| line.kind).collect(), *value)
                }
                value => (vec![], value),
            },
        };

        lines.push(StmtKind::Return(Some(self.well(value))));
        lines
    }

    /// A value as the result of the function, which says that nothing failed if it could.
    fn well(&self, value: Expr) -> Expr {
        match self.raises {
            Some(_) => Expr::call("Ok", value),
            None => value,
        }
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
    if let Some(value) = value {
        body.push(Stmt { kind: StmtKind::Last(value), span });
    }
}
