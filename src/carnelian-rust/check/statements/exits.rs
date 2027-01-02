//! Calls that never come back.

use crate::check::checker::Checker;
use crate::check::crates::Taken;
use crate::program;
use crate::stdlib::is_own;
use crate::syntax::tree::{Arm, Expr, ExprKind, Function, Stmt, StmtKind};
use crate::syntax::write_value;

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
        self.leaves_for_good(&value.kind)
    }

    /// Whether what was made of a call never comes back.
    fn leaves_for_good(&self, made: &program::ExprKind) -> bool {
        match made {
            program::ExprKind::Call { function, .. } => {
                self.heads.get(function).is_some_and(|head| head.exits)
            }
            program::ExprKind::Rust(call) => call.exits,
            program::ExprKind::Hold { body, .. } => self.never_comes_back(body),
            _ => false,
        }
    }

    /// The value at the end of a function, which may be such a call.
    pub fn last_value(&mut self, written: &Expr) -> program::Expr {
        let outer = self.alone.replace(written.span);
        let value = self.value(written);
        self.alone = outer;
        value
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

    /// The lines of a case. In a `match` that gives a value, one that only calls something that never comes back has
    /// no value for what takes the others, and leaves.
    pub fn lines_of_case(&mut self, arm: &Arm) -> Vec<program::Stmt> {
        match arm.given().filter(|value| self.exits(value)) {
            Some(call) => {
                let kind = StmtKind::Value(call.clone());
                self.block(&[Stmt { kind, span: call.span }])
            }
            None => self.block(&arm.body),
        }
    }

    /// The same question about a line that is not reached yet. The lines up to it may give the name another meaning.
    pub fn exits_behind(&self, line: &Expr, bound: impl FnOnce() -> Vec<String>) -> bool {
        let ExprKind::Call { callee, .. } = &line.kind else { return false };
        let name = match &callee.kind {
            ExprKind::Attribute { of, .. } => of.name(),
            _ => callee.name(),
        };
        self.exits(line) && !name.is_some_and(|name| bound().iter().any(|one| one == name))
    }

    /// Says that such a call stands where a value is needed.
    pub fn is_no_value(&mut self, call: &Expr, made: &program::ExprKind) -> bool {
        let is_missing = self.alone != Some(call.span) && self.leaves_for_good(made);
        if is_missing {
            let written = write_value(call);
            let message = format!("`{}` never comes back, so it has no value", called(&written));
            self.wrong_type(call.span, message, "put it on a line of its own", written);
        }
        is_missing
    }
}

/// What a written call names, without its arguments.
fn called(written: &str) -> &str {
    written.split('(').next().unwrap_or(written)
}
