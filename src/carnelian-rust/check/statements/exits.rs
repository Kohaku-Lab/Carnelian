//! Calls that never come back.

use std::borrow::Cow;

use crate::check::checker::Checker;
use crate::check::crates::Taken;
use crate::program;
use crate::stdlib::is_own;
use crate::syntax::tree::{Arm, Expr, ExprKind, Function, StmtKind};

impl Checker {
    /// Whether a function of the library says with `-> Never` that no call of it comes back.
    pub fn never_returns(&self, function: &Function) -> bool {
        let says = function.gives.as_ref().is_some_and(|one| one.name.text == "Never");
        says && is_own(&self.own_source)
    }

    /// Whether a line is a call that never comes back, as the library or Rust declares it.
    pub fn exits(&self, line: &Expr) -> bool {
        let ExprKind::Call { callee, .. } = &line.kind else { return false };

        match &callee.kind {
            ExprKind::Name(name) if self.meaning(name).is_none() => {
                match (self.heads.get(&self.full(name)), self.taken.get(name)) {
                    (Some(head), _) => head.exits,
                    (None, Some(Taken::Function(_, one))) => {
                        one.as_ref().as_ref().is_ok_and(|one| one.exits)
                    }
                    _ => false,
                }
            }

            ExprKind::Attribute { of, name } => {
                let ExprKind::Name(owner) = &of.kind else { return false };
                let Some(Taken::Type(path)) = self.taken.get(owner) else { return false };
                let found = self.type_at(path).and_then(|one| one.functions.get(&name.text));
                self.meaning(owner).is_none() && matches!(found, Some(Ok(one)) if one.exits)
            }
            _ => false,
        }
    }

    /// The same of a call that was read.
    pub fn never_comes_back(&self, value: &program::Expr) -> bool {
        match &value.kind {
            program::ExprKind::Call { function, .. } => {
                self.heads.get(function).is_some_and(|head| head.exits)
            }
            program::ExprKind::Rust(call) => call.exits,
            program::ExprKind::Hold { body, .. } => self.never_comes_back(body),
            _ => false,
        }
    }

    /// The lines of a function that ends with such a call, which is then no value of it.
    pub fn last_call(&self, value: &mut Option<program::Expr>) -> Vec<program::Stmt> {
        let Some(call) = value.take_if(|value| self.never_comes_back(value)) else {
            return Vec::new();
        };

        let span = call.span;
        let lines = [program::StmtKind::Value(call), program::StmtKind::Exited];
        lines.map(|kind| program::Stmt { kind, span }).to_vec()
    }

    /// The cases of a `match` that gives a value. One that only calls something that never comes back has no value for
    /// what takes the others, and leaves.
    pub fn leaving_arms<'a>(&self, taker: Option<&StmtKind>, arms: &'a [Arm]) -> Cow<'a, [Arm]> {
        let call = |arm: &Arm| {
            let [line] = arm.body.as_slice() else { return None };
            let value = taker.and_then(|taker| line.given_to(taker))?;
            self.exits(value).then(|| value.clone())
        };
        if !arms.iter().any(|arm| call(arm).is_some()) {
            return Cow::Borrowed(arms);
        }

        let mut arms = arms.to_vec();
        for arm in &mut arms {
            if let Some(value) = call(arm) {
                arm.body[0].kind = StmtKind::Value(value);
            }
        }
        Cow::Owned(arms)
    }
}
