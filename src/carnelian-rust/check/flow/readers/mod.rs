//! Lifetimes of independent workers reading an input in the same block.

use std::collections::BTreeMap;

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Rescue, Role, RustName, Stmt, StmtKind, VarId};
use crate::source::Span;
use crate::types::Type;

/// A read interval starts with one job. A second reader justifies sharing the allocation.
struct Interval {
    start: usize,
    sent: Span,
    pending: Vec<VarId>,
    readers: Vec<String>,
}

/// Outstanding readers of local owners, indexed by the source binding.
#[derive(Default)]
pub struct Readers(BTreeMap<VarId, Interval>);

/// The successful wait whose continuation follows this line, if any.
fn completed(line: &Stmt) -> Option<VarId> {
    let value = match &line.kind {
        StmtKind::Set { value, .. } | StmtKind::Value(value) => value,
        _ => return None,
    };
    let ExprKind::Handled { call, how: Rescue::Stop, .. } = &value.kind else { return None };
    let ExprKind::Rust(wait) = &call.kind else { return None };
    if !matches!(wait.name, RustName::Future)
        && !matches!(&wait.name, RustName::Method(n) if n == "join")
    {
        return None;
    }

    let receiver = wait.of.as_ref()?;
    let expr = match &receiver.kind {
        ExprKind::Give(one) => &**one,
        _ => receiver,
    };
    if let ExprKind::Local(handle) = expr.kind {
        Some(handle)
    } else {
        None
    }
}

/// The direct work and its handle, with the inputs it borrows from the worker.
fn launched(line: &Stmt) -> Option<(VarId, &Expr, Vec<VarId>)> {
    let StmtKind::Set { var, value, is_first: true } = &line.kind else { return None };
    let ExprKind::Rust(spawn) = &value.kind else { return None };
    let RustName::Path(path) = &spawn.name else { return None };
    let [task] = &spawn.args[..] else { return None };
    let ids: Vec<_> = match (&task.kind, path.as_str()) {
        (ExprKind::Closure(one), "std::thread::spawn") => {
            let result = one.value.as_ref()?;
            one.looks.iter().filter_map(Expr::root).filter(|id| !changes(result, *id)).collect()
        }

        (ExprKind::Call { args, .. }, "tokio::spawn" | "tokio::task::spawn") => args
            .iter()
            .filter_map(|arg| {
                let ExprKind::Own(inner) = &arg.kind else { return None };
                let ExprKind::View(source) = &inner.kind else { return None };
                source.root()
            })
            .collect(),
        _ => return None,
    };
    Some((*var, task, ids))
}

/// Changing or consuming an input requires every concurrent reader to have finished.
fn changes(expr: &Expr, id: VarId) -> bool {
    let mut changed = expr.changed_vars().contains(&id);
    expr.walk(&mut |part| match &part.kind {
        ExprKind::Own(inner) if matches!(inner.kind, ExprKind::View(_)) => {}
        ExprKind::Give(inner) | ExprKind::Own(inner) => changed |= inner.vars().contains(&id),
        ExprKind::Rust(call) if call.writes_atomic() => {
            changed |= call.of.as_ref().is_some_and(|of| of.vars().contains(&id));
        }
        _ => {}
    });
    changed
}

/// Include every branch and cleanup path that might run while the worker is alive.
fn touches(line: &Stmt, id: VarId) -> bool {
    line.values().iter().any(|expr| expr.vars().contains(&id))
        || line.blocks().iter().any(|block| block.iter().any(|stmt| touches(stmt, id)))
}

/// Giving a name a second meaning cannot revive the owner of the first binding.
fn rebound(line: &Stmt, handles: &[VarId]) -> bool {
    matches!(line.kind, StmtKind::Set { var, .. } if handles.contains(&var))
        || line.blocks().iter().any(|block| block.iter().any(|stmt| rebound(stmt, handles)))
}

/// A borrowed value cannot be reassigned or saved through a second name during a read.
fn exclusive(line: &Stmt, id: VarId) -> bool {
    if line.blocks().iter().any(|block| block.iter().any(|stmt| exclusive(stmt, id))) {
        return true;
    }
    match &line.kind {
        StmtKind::Set { var, value, .. }
            if *var == id || matches!(value.kind, ExprKind::Local(alias) if alias == id) =>
        {
            true
        }

        StmtKind::Put { place, .. } | StmtKind::Update { place, .. } | StmtKind::Delete(place)
            if place.vars().contains(&id) =>
        {
            true
        }
        StmtKind::Swap { of, .. } if of.vars().contains(&id) => true,
        _ => line.values().iter().any(|expr| changes(expr, id)),
    }
}

impl Readers {
    /// Distinguish moving a source to a single worker from using it concurrently.
    pub fn observe(&mut self, checker: &mut Checker, line: &Stmt) {
        let launch = launched(line);
        let completed = completed(line);
        let ids = self.0.keys().copied().collect::<Vec<_>>();

        for id in ids {
            let interval = self.0.get_mut(&id).unwrap();
            if rebound(line, &interval.pending) {
                let name = &checker.vars[id].name;
                let why = format!("this would replace a job that is still reading `{name}`; wait for the original job first");
                checker.wrong(Kind::Type, line.span, why);
                continue;
            }

            if let Some(job) = completed {
                interval.pending.retain(|&var| var != job);
            }
            if interval.pending.is_empty() {
                self.finish(checker, id, Some(line.span.start));
                continue;
            }

            if launch.as_ref().is_some_and(|(_, _, inputs)| inputs.contains(&id)) {
                continue;
            }

            if exclusive(line, id) || checker.state.sent.contains_key(&id) {
                let job = &checker.vars[interval.pending[0]].name;
                let name = &checker.vars[id].name;
                let why = format!("`{job}` may still be reading `{name}`; wait for `{job}` before changing `{name}`");
                checker.wrong(Kind::Type, line.span, why);
            } else if touches(line, id) && !interval.readers.iter().any(|s| s == "the caller") {
                interval.readers.push("the caller".into());
            }
        }

        if let Some((job, task, inputs)) = launch {
            for id in inputs {
                self.start(checker, id, job, task.span, line.span.start);
            }
        }
    }

    /// Leave the ordinary handoff intact unless a second reader actually exists.
    fn start(&mut self, checker: &mut Checker, id: VarId, job: VarId, sent: Span, start: usize) {
        let var = &checker.vars[id];
        if !checker.loops.is_empty()
            || var.role != Role::Local
            || !matches!(var.ty, Type::List(_) | Type::Class(..))
            || checker.state.sent.get(&id) != Some(&sent)
        {
            return;
        }

        checker.state.sent.remove(&id);
        let interval = self.0.entry(id).or_insert_with(|| Interval {
            start,
            sent,
            pending: Vec::new(),
            readers: Vec::new(),
        });
        interval.pending.push(job);
        interval.readers.push(checker.vars[job].name.clone());
    }

    /// A completed group can return its only remaining owner. An escaped group cannot.
    fn finish(&mut self, checker: &mut Checker, id: VarId, end: Option<usize>) {
        let interval = self.0.remove(&id).unwrap();
        if interval.readers.len() == 1 || end.is_none() {
            checker.state.sent.insert(id, interval.sent);
        }
        if interval.readers.len() > 1 {
            checker.vars[id].readers.push((interval.start, end, interval.readers));
        }
    }

    /// Unjoined jobs retain their inputs beyond this block.
    pub fn close(&mut self, checker: &mut Checker) {
        while let Some(&id) = self.0.keys().next() {
            self.finish(checker, id, None);
        }
    }
}
