//! A worker can hand its inputs back to the caller on a successful join.

use crate::check::checker::Checker;
use crate::program::{
    Expr, ExprKind, Rescue, Role, RustName, Slot, Stmt, StmtKind, VarId, Variable,
};
use crate::types::Type;

/// The preceding unaliased local whose exact handle is being consumed here.
fn started(before: &mut [Stmt], handle: VarId) -> Option<&mut Expr> {
    for line in before.iter_mut().rev() {
        if let StmtKind::Set { var, is_first: true, .. } = &line.kind {
            if *var == handle {
                let StmtKind::Set { value, .. } = &mut line.kind else { unreachable!() };
                return Some(value);
            }
        }

        if !matches!(
            line.kind,
            StmtKind::Set { .. } | StmtKind::Value(_) | StmtKind::Pass | StmtKind::Unpack { .. }
        ) || line.values().iter().any(|expr| expr.vars().contains(&handle))
        {
            break;
        }
    }
    None
}

/// The only successful continuation of this statement follows a completed join.
fn joined(value: &mut Expr) -> Option<(VarId, &mut Expr)> {
    let ExprKind::Handled { call, how: Rescue::Stop, .. } = &mut value.kind else { return None };
    let ExprKind::Rust(wait) = &call.kind else { return None };
    if !matches!(&wait.name, RustName::Future)
        && !matches!(&wait.name, RustName::Method(name) if name == "join")
    {
        return None;
    }

    let receiver = wait.of.as_ref()?;
    let inner = match &receiver.kind {
        ExprKind::Give(input) => &**input,
        _ => receiver,
    };
    let ExprKind::Local(handle) = inner.kind else { return None };
    Some((handle, call))
}

/// Only a retained thread callback, never an arbitrary callable that may outlive the join.
fn callback(start: &mut Expr) -> Option<&mut Expr> {
    let ExprKind::Rust(spawn) = &mut start.kind else { return None };
    if !matches!(&spawn.name, RustName::Path(path) if matches!(path.as_str(), "std::thread::spawn" | "tokio::spawn" | "tokio::task::spawn"))
    {
        return None;
    }
    let [function] = &mut spawn.args[..] else { return None };
    Some(function)
}

/// A value given away by the worker cannot also be returned to the waiting caller.
fn consumed(result: &Expr, id: VarId) -> bool {
    let mut taken = false;
    result.walk(&mut |value| {
        if let ExprKind::Give(input) | ExprKind::Own(input) = &value.kind {
            taken |= input.vars().contains(&id);
        }
    });
    taken
}

impl Checker {
    /// Restore the actual owner, not a copy of the value it held before launch.
    pub fn recover_job(&mut self, before: &mut [Stmt], line: &mut Stmt) {
        if self.state.sent.is_empty() || !self.loops.is_empty() {
            return;
        }
        let (dest, value) = match &mut line.kind {
            StmtKind::Set { var, value, .. } => (Some(*var), value),
            StmtKind::Value(value) => (None, value),
            _ => return,
        };

        let Some((job, call)) = joined(value) else { return };
        if self.vars[job].changes || self.vars[job].has_alias {
            return;
        }

        let Some(start) = started(before, job) else { return };
        let Some(fun) = callback(start) else { return };
        let Some((pair, owners)) = self.returned_inputs(fun, line.span.end, &call.ty) else {
            return;
        };
        call.ty = pair.clone();

        let output = dest.unwrap_or_else(|| self.discarded(value));
        value.ty = pair;
        let slot = Slot::Several(
            std::iter::once(output).chain(owners.iter().copied()).map(Slot::One).collect(),
        );
        line.kind = StmtKind::Unpack { slot, value: value.clone() };
        for id in owners {
            self.state.sent.remove(&id);
        }
    }

    /// The call inside a worker can borrow a value that the worker owns until its last poll.
    fn returned_inputs(
        &self,
        fun: &mut Expr,
        end: usize,
        output: &Type,
    ) -> Option<(Type, Vec<VarId>)> {
        if let ExprKind::Call { args, returned, is_async: true, .. } = &mut fun.kind {
            let mut owners = Vec::new();

            for (at, arg) in args.iter().enumerate() {
                let ExprKind::Own(inner) = &arg.kind else { continue };
                let (ExprKind::Lend(source) | ExprKind::View(source)) = &inner.kind else {
                    continue;
                };
                let Some(id) = source.root() else { continue };
                if self.needed_again(id, fun.span, end) {
                    returned.push(at);
                    owners.push(id);
                }
            }

            return (!owners.is_empty())
                .then(|| (self.handoff_result_type(output, &owners), owners));
        }

        let ExprKind::Closure(closure) = &mut fun.kind else { return None };
        let result = closure.value.as_mut()?;
        let mut owners = Vec::new();

        for input in &closure.looks {
            let Some(id) = input.root() else { continue };
            if self.needed_again(id, fun.span, end) && !consumed(result, id) {
                owners.push(id);
            }
        }
        if owners.is_empty() {
            return None;
        }

        let pair = self.job_result(result, &owners);
        closure.gives = pair.clone();
        if let Type::Function(sig) = &mut fun.ty {
            sig.gives = pair.clone();
        }

        Some((pair, owners))
    }

    /// Preserve the representation of every owner when packaging a completed worker's result.
    fn handoff_result_type(&self, output: &Type, owners: &[VarId]) -> Type {
        let types = owners.iter().map(|&id| Type::Own(Box::new(self.vars[id].ty.clone())));
        Type::Tuple(std::iter::once(output.clone()).chain(types).collect())
    }

    /// The worker's private result keeps the user value first and the owners as plain data.
    fn job_result(&self, result: &mut Expr, owners: &[VarId]) -> Type {
        let mut parts = vec![result.clone()];
        for &id in owners {
            parts.push(Expr {
                kind: ExprKind::Local(id),
                ty: self.vars[id].ty.clone(),
                span: result.span,
            });
        }
        let pair = self.handoff_result_type(&result.ty, owners);

        result.kind = ExprKind::Tuple(parts);
        result.ty = pair.clone();
        pair
    }

    /// Only captures actually sent to this job, with a use after the wait, need returning.
    fn needed_again(&self, id: VarId, span: crate::source::Span, end: usize) -> bool {
        let var = &self.vars[id];
        var.role == Role::Local
            && matches!(var.ty, Type::List(_) | Type::Class(..))
            && self.state.sent.get(&id) == Some(&span)
            && self.mentions.iter().any(|m| m.at >= end && m.name == var.name)
    }

    /// A missing result name still leaves the returned owners to unpack.
    fn discarded(&mut self, value: &Expr) -> VarId {
        let slot = self.vars.len();
        self.vars.push(Variable::new("_", value.ty.clone(), Role::Local, value.span.start));
        slot
    }
}
