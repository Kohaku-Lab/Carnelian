//! What a function gives.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, StmtKind};
use crate::lower::statements::block::apart;
use crate::program::{self, ExprKind};

impl Lowerer<'_> {
    /// `return value`.
    pub fn returned(&mut self, value: Option<&program::Expr>) -> Vec<StmtKind> {
        let Some(value) = value else {
            let given = self.raises.is_some().then(|| self.well(Expr::Unit));
            return vec![StmtKind::Return(given)];
        };

        let (mut lines, value) = match &value.kind {
            ExprKind::Comprehension(made) => {
                let out = self.plan.free("out");
                (self.build(made, &out, false), Expr::Name(out))
            }
            _ => apart(self.owned(value)),
        };
        lines.push(StmtKind::Return(Some(self.well(value))));
        lines
    }

    /// A value as the result of the function, which says that nothing failed if it could.
    pub fn well(&self, value: Expr) -> Expr {
        match self.raises {
            Some(_) => Expr::call("Ok", value),
            None => value,
        }
    }
}
