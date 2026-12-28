//! The lines of a function.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Stmt, StmtKind};
use crate::program;

impl Lowerer<'_> {
    /// The lines of a function, up to the first that ends it.
    pub fn body(&mut self, lines: &[program::Stmt]) -> Vec<Stmt> {
        let reached = match lines.iter().position(program::Stmt::ends_block) {
            Some(end) => &lines[..=end],
            None => lines,
        };

        let mut body: Vec<Stmt> = reached
            .iter()
            .filter_map(|line| Some(Stmt { kind: self.statement(line)?, span: line.span }))
            .collect();

        end_without_return(&mut body);
        body
    }

    /// One line, unless Rust needs none for it.
    fn statement(&mut self, line: &program::Stmt) -> Option<StmtKind> {
        match &line.kind {
            program::StmtKind::Pass => None,
            program::StmtKind::Value(value) => Some(StmtKind::Value(self.value(value))),
            program::StmtKind::Return(value) => {
                Some(StmtKind::Return(value.as_ref().map(|value| self.value(value))))
            }
        }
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
