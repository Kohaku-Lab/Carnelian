//! Worker entries for calls reached through other calls and for their receivers.

use crate::homes::together::local;
use crate::homes::together::workers::loans::Loans;
use crate::homes::together::workers::Entries;
use crate::homes::{name_of, Graph, Reach};
use crate::program::{Expr, ExprKind, Function, Mode, Param, Passing, Program, Role, WorkerCall};
use crate::steps::{Body, Does, Kind, Step};
use crate::types::Type;

/// Specialization is useful only if the underlying data can cross the thread boundary.
fn candidate(f: &Function, reach: &Reach) -> bool {
    let usable = |ty: &Type| {
        matches!(ty, Type::List(_) | Type::Class(..)) && local(reach, ty, true).is_none()
    };

    !f.is_local
        && !f.yields
        && f.decorators.is_empty()
        && f.generics.is_empty()
        && f.lent.is_none()
        && !f.is_python
        && !f.is_test
        && f.params.iter().any(|p| !p.is_view && p.mode != Mode::Take && usable(&p.ty))
}

impl Entries {
    /// A method has the same parameter numbering in a summary as in its worker entry.
    pub(super) fn collect(&mut self, program: &Program, reach: &Reach, loans: &Loans) {
        for (f, class) in program.all_functions() {
            let key = name_of(&f.name, class);
            self.names.insert(key.clone());
            let Some(original) = entry(f, class) else { continue };
            if !candidate(&original, reach) {
                continue;
            }

            let eligible = original.params.iter().enumerate().all(|(at, p)| {
                !matches!(p.ty, Type::List(_) | Type::Class(..))
                    || p.is_view
                    || p.mode == Mode::Take
                    || loans.allows(&key, at, p.mode == Mode::Mutable)
            });
            if eligible {
                self.functions.insert(key, original);
            } else if !crate::homes::is_object(&original.gives) {
                self.unavailable.insert(key);
            }
        }
    }

    /// Reserve the entry before following any calls, including a recursive call to itself.
    pub(super) fn request(&mut self, key: &str) -> bool {
        let Some(original) = self.functions.get(key) else { return false };
        if crate::homes::is_object(&original.gives)
            || self.made.get(key).is_some_and(|made| made.gives_own != original.gives_own)
        {
            return false;
        }

        self.made.entry(key.to_owned()).or_insert_with(|| {
            self.pending.push(key.to_owned());
            make(original, key, &mut self.names)
        });
        true
    }

    /// Visit each requested entry exactly once, using the same graph as the borrow proof.
    pub(super) fn follow(&mut self, bodies: &[(String, Body)]) {
        while let Some(key) = self.pending.pop() {
            let mut worker = self.made[&key].clone();
            if let Some((_, body)) = bodies.iter().find(|(name, _)| *name == key) {
                self.forward(&mut worker, body, true);
            }
            self.made.insert(key, worker);
        }
    }

    /// Follow calls at any nesting depth, including conditions and arguments of other calls.
    pub(super) fn forward(&mut self, f: &mut Function, body: &Body, worker: bool) {
        let borrowed = |id: usize| {
            matches!(body.slots[id].kind, Kind::Reading | Kind::WorkerRecord)
                || worker && f.params.get(id).is_some_and(|p| p.is_view)
        };
        if !worker
            && !body.slots.iter().any(|s| matches!(s.kind, Kind::Reading | Kind::WorkerRecord))
        {
            return;
        }

        for line in Graph::new(body).lines {
            let (Step::Call { does, args, .. } | Step::Try { does, args, .. }) = &line.step else {
                continue;
            };
            if !matches!(does, Does::Function { .. } | Does::Method { .. })
                || !args.iter().copied().any(borrowed)
            {
                continue;
            }
            if !worker && matches!(does, Does::Method { .. }) {
                continue;
            }
            let Some(key) = does.name() else { continue };
            if !self.request(&key) {
                continue;
            }

            let entry = &self.made[&key];
            let params = entry.params.iter().enumerate();
            let views = params.filter_map(|(at, p)| p.is_view.then_some(at)).collect();
            f.worker_calls.push(WorkerCall {
                site: line.span,
                original: key,
                entry: entry.name.clone(),
                views,
                payload: None,
            });
        }
    }

    /// Make the receiver the first argument, preserving the order of evaluation.
    pub(super) fn receiver(&self, value: &mut Expr) {
        let ExprKind::CallMethod { is_async: false, class, name, of, args, changes: false, .. } =
            &mut value.kind
        else {
            return;
        };
        let function = format!("{class}.{name}");
        if !self.functions.contains_key(&function) || crate::homes::is_object(&value.ty) {
            return;
        }
        args.insert(0, of.as_ref().clone());
        value.kind = ExprKind::Call {
            is_async: false,
            returned: Vec::new(),
            function,
            args: std::mem::take(args),
            types: Vec::new(),
            is_told: true,
            lent: None,
            gives_own: None,
        };
    }
}

/// Reuse the same body, with a separate calling convention for worker-only inputs.
pub(super) fn make(
    original: &Function,
    key: &str,
    names: &mut std::collections::BTreeSet<String>,
) -> Function {
    let mut worker = original.clone();
    worker.name = format!("__worker_{}", key.replace('.', "_"));
    while !names.insert(worker.name.clone()) {
        worker.name.push('_');
    }

    worker.is_local = true;
    worker.worker_of = Some(key.to_owned());
    for (param, var) in worker.params.iter_mut().zip(&mut worker.vars) {
        if param.mode != Mode::Take && matches!(param.ty, Type::List(_) | Type::Class(..)) {
            param.is_view = true;
            var.is_view = true;
        }
    }
    worker
}

/// The receiver already occupies variable zero. Only its parameter declaration is implicit.
fn entry(f: &Function, class: Option<&str>) -> Option<Function> {
    if class.is_none() {
        return Some(f.clone());
    }
    if f.receiver != Some(Mode::Read) || f.above_of.is_some() || f.contract.is_some() {
        return None;
    }
    let mut one = f.clone();
    let mut name = "__receiver".to_owned();
    while f.vars.iter().any(|var| var.name == name) {
        name.push('_');
    }

    let me = one.vars.first_mut()?;
    if !matches!(me.role, Role::Me(Mode::Read)) {
        return None;
    }
    me.role = Role::Param(Mode::Read);
    me.name.clone_from(&name);
    one.receiver = None;
    one.is_spare = false;

    let receiver = Param {
        name,
        ty: me.ty.clone(),
        mode: Mode::Read,
        passing: Passing::Either,
        is_view: false,
        is_open: false,
        boxed: false,
        default: None,
        span: None,
    };

    one.params.insert(0, receiver);
    Some(one)
}
