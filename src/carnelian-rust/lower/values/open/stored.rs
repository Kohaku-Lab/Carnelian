//! Owning a callback and the values it needs after this call.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Stmt, StmtKind};
use crate::lower::types::owned;
use crate::lower::values::Rep;
use crate::program::{self, Closure, ExprKind, VarId};
use crate::types::Type;

impl Lowerer<'_> {
    /// Gives a callback its own environment and shares it when a common type is needed.
    pub fn stored(&mut self, one: &Closure, ty: Option<&Type>) -> Expr {
        let mut body = Vec::new();
        let mut before = Vec::new();
        for capture in &one.looks {
            let Some(var) = capture.root() else { continue };
            let copied = self.derefs.contains(&var);
            if capture.ty.is_plain() && !copied {
                continue;
            }

            let made = self.value(capture);
            let value = Some(self.kept(made, capture));
            let name = self.plan.rust(var);
            let kind = StmtKind::Let { mutable: false, name, ty: None, value };
            body.push(Stmt { kind, span: capture.span });
            before.push((var, self.reps[var], copied));
            self.derefs.remove(&var);
            self.reps[var] = if copied { Rep::Plain } else { Rep::Place };
        }

        let function = Box::new(self.closure(one, true));
        for (var, rep, copied) in before {
            self.reps[var] = rep;
            if copied {
                self.derefs.insert(var);
            }
        }

        let value = Expr::Stored { function, ty: ty.map(owned) };
        if body.is_empty() {
            value
        } else {
            Expr::Block { body, value: Box::new(value) }
        }
    }

    /// An owned closure for a Rust function that can retain its argument.
    pub fn retained(&mut self, value: &program::Expr, arity: usize) -> Expr {
        if let ExprKind::Closure(one) = &value.kind {
            return self.stored(one, None);
        }
        if let ExprKind::Local(var) = value.kind {
            if self.plan.own.contains(&var) {
                return Expr::Name(self.plan.rust(var));
            }
        }

        let name = self.plan.fresh("callback");
        let kind = StmtKind::Let {
            mutable: false,
            name: name.clone(),
            ty: None,
            value: Some(self.owned(value)),
        };
        let body = vec![Stmt { kind, span: value.span }];

        let params: Vec<_> = (0..arity).map(|at| format!("arg{at}")).collect();
        let args = params.iter().cloned().map(Expr::Name).collect();
        let call = Expr::Call { function: name, args };
        let function = Box::new(Expr::Closure { params, value: Box::new(call) });
        Expr::Block { body, value: Box::new(Expr::Stored { function, ty: None }) }
    }

    /// Whether a name denotes an owned callback.
    pub fn owns_callback(&self, var: VarId) -> bool {
        self.plan.told.vars.get(var).is_some_and(|one| one.stored)
    }

    /// An existing callback for a parameter that merely calls it.
    pub fn borrowed_callback(&mut self, value: &program::Expr) -> Expr {
        if matches!(value.kind, ExprKind::Local(var) if self.plan.own.contains(&var)) {
            return self.plain(value);
        }

        let borrowed = match &value.kind {
            ExprKind::Closure(_) => true,
            ExprKind::Local(var) => !program::by_steps() && !self.owns_callback(*var),
            _ => false,
        };
        if borrowed {
            self.value(value).read()
        } else {
            self.plain(value).method("as_ref", vec![])
        }
    }
}
