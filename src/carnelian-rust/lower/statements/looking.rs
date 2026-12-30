//! Names that are references to something that stays where it is.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, StmtKind};
use crate::lower::types::lent;
use crate::lower::values::Rep;
use crate::program::{self, ExprKind, VarId};
use crate::types::Type;

impl Lowerer<'_> {
    /// The line for a name that means a part of what the function was given: a reference to it.
    pub fn means(&mut self, var: VarId, value: &program::Expr, is_first: bool) -> StmtKind {
        let (mutable, name) = (self.plan.changes(var), self.plan.rust(var));
        let is_none = matches!(value.kind, ExprKind::Nothing);
        let ty = is_none.then(|| lent(&value.ty, false));

        self.reps[var] = match &value.ty {
            Type::Maybe(_) => Rep::Inside,
            ty if ty.is_slice() => Rep::Slice,
            _ => Rep::Ref,
        };
        let value = self.part(value);
        match is_first {
            true => StmtKind::Let { mutable, name, ty, value: Some(value) },
            false => StmtKind::Assign { place: Expr::Name(name), value },
        }
    }

    /// The line for a name that only looks at what a function lends, which stays where it is as long as nothing changes
    /// there.
    pub fn look(&mut self, var: VarId, value: &program::Expr) -> Option<StmtKind> {
        let (mutable, name) = (self.plan.changes(var), self.plan.rust(var));
        if self.plan.is_view(var) && matches!(value.kind, ExprKind::List(_)) {
            let value = Some(self.lent(value));
            return Some(StmtKind::Let { mutable, name, ty: None, value });
        }
        if self.plan.is_view(var) && value.lends().is_some() {
            let value = Some(self.call_itself(value));
            return Some(StmtKind::Let { mutable, name, ty: None, value });
        }

        if self.plan.is_view(var) {
            if let ExprKind::Sorted(sort) = &value.kind {
                let as_str = self.plan.holds_pieces(var);
                if let Some(refs) = self.sorted_refs(sort, value.span, as_str) {
                    return Some(StmtKind::Let { mutable, name, ty: None, value: Some(refs) });
                }
            }
        }

        if self.plan.looks(var) && self.is_boxed_field(value) {
            self.reps[var] = Rep::Inside;
            let value = Some(self.read_maybe(value, value.ty.bare()));
            return Some(StmtKind::Let { mutable, name, ty: None, value });
        }

        let made = self.plan.looks(var).then(|| self.value(value))?;
        if matches!(made.rep, Rep::New | Rep::Plain) {
            let value = Some(made.expr);
            return Some(StmtKind::Let { mutable, name, ty: None, value });
        }
        self.reps[var] = if made.rep == Rep::Place { Rep::Ref } else { made.rep };
        Some(StmtKind::Let { mutable, name, ty: None, value: Some(made.read()) })
    }
}
