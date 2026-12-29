//! Owning a callback and the values it needs after this call.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Stmt, StmtKind};
use crate::lower::types::owned;
use crate::lower::values::Rep;
use crate::program::{self, Closure, ExprKind, VarId};
use crate::types::Type;

impl Lowerer<'_> {
    /// Gives a callback its own environment and coerces it to its stored type.
    pub fn stored(&mut self, one: &Closure, ty: &Type) -> Expr {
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

        let function = match self.closure(one) {
            Expr::Closure { params, value } if one.gives != Type::None => {
                let span = one.value.as_ref().map(|expr| expr.span).unwrap_or_default();
                let body = vec![Stmt { kind: StmtKind::Last(*value), span }];
                Expr::Function { params, gives: Some(owned(&one.gives)), body }
            }
            other => other,
        };

        let function = Box::new(function);
        for (var, rep, copied) in before {
            self.reps[var] = rep;
            if copied {
                self.derefs.insert(var);
            }
        }

        let value = Expr::Stored { function, ty: owned(ty) };
        if body.is_empty() {
            value
        } else {
            Expr::Block { body, value: Box::new(value) }
        }
    }

    /// Whether a name denotes an owned callback.
    pub fn owns_callback(&self, var: VarId) -> bool {
        self.plan.told.vars.get(var).is_some_and(|one| one.stored)
    }

    /// An existing callback for a parameter that merely calls it.
    pub fn borrowed_callback(&mut self, value: &program::Expr) -> Expr {
        let borrowed = match &value.kind {
            ExprKind::Closure(_) => true,
            ExprKind::Local(var) => !self.owns_callback(*var),
            _ => false,
        };
        if borrowed {
            self.value(value).read()
        } else {
            self.plain(value).method("as_ref", vec![])
        }
    }
}
