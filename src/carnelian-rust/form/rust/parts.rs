//! What is inside of lines, for those who go through them.

use crate::form::rust::{Expr, Stmt, StmtKind};

impl StmtKind {
    /// The values of a line that are worked out before anything below it, in that order.
    pub fn values(&self) -> Vec<&Expr> {
        match self {
            StmtKind::Return(value) => value.iter().collect(),
            StmtKind::Let { value, .. } => value.iter().collect(),
            StmtKind::Last(one) | StmtKind::Value(one) | StmtKind::Unused(one) => vec![one],
            StmtKind::Assign { place, value } | StmtKind::Compute { place, value, .. } => {
                vec![value, place]
            }

            StmtKind::LetSome { value: one, .. }
            | StmtKind::Collect { items: one, .. }
            | StmtKind::For { source: one, .. }
            | StmtKind::Match { subject: one, .. }
            | StmtKind::If { condition: one, .. } => vec![one],
            StmtKind::While { condition, .. } => condition.iter().collect(),
            _ => Vec::new(),
        }
    }

    /// The same to change them.
    pub fn values_mut(&mut self) -> Vec<&mut Expr> {
        match self {
            StmtKind::Return(value) => value.iter_mut().collect(),
            StmtKind::Let { value, .. } => value.iter_mut().collect(),
            StmtKind::Last(one) | StmtKind::Value(one) | StmtKind::Unused(one) => vec![one],
            StmtKind::Assign { place, value } | StmtKind::Compute { place, value, .. } => {
                vec![value, place]
            }

            StmtKind::LetSome { value: one, .. }
            | StmtKind::Collect { items: one, .. }
            | StmtKind::For { source: one, .. }
            | StmtKind::Match { subject: one, .. }
            | StmtKind::If { condition: one, .. } => vec![one],
            StmtKind::While { condition, .. } => condition.iter_mut().collect(),
            _ => Vec::new(),
        }
    }

    /// The blocks right below a line.
    pub fn blocks_mut(&mut self) -> Vec<&mut Vec<Stmt>> {
        match self {
            StmtKind::Collect { lines: one, .. }
            | StmtKind::LetSome { otherwise: one, .. }
            | StmtKind::For { body: one, .. }
            | StmtKind::While { body: one, .. } => vec![one],

            StmtKind::If { body, otherwise, .. } => vec![body, otherwise],
            StmtKind::Match { arms, .. } => arms.iter_mut().map(|arm| &mut arm.body).collect(),
            _ => Vec::new(),
        }
    }
}
