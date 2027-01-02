//! The caller prepares the arguments and starts all scoped workers through a single gate.

use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, Stmt, StmtKind};
use crate::steps::{Line, Step};

impl<'a> Plain<'a> {
    /// Puts the literals of a call right into it.
    pub(super) fn literals(&self, job: &Line, call: &mut Expr, before: &mut Vec<Stmt>) {
        let Expr::Call { args, .. } = call else { return };
        for (at, arg) in args.iter_mut().enumerate() {
            let Some(slot) = job.step.arg(at) else { continue };
            let Expr::Name(name) = arg else { continue };
            if self.body.slots[slot].name.is_some() || name != self.names.of(slot) {
                continue;
            }

            let Some(index) = before.iter().rposition(|one| {
                let StmtKind::Let { name: id, value: Some(value), mutable: false, .. } = &one.kind
                else {
                    return false;
                };

                let literal =
                    matches!(value, Expr::Int(_) | Expr::Bool(_) | Expr::Float(_) | Expr::Text(_));
                id == name
                    && literal
                    && one.span.start >= job.span.start
                    && one.span.end <= job.span.end
            }) else {
                continue;
            };

            if let StmtKind::Let { value: Some(value), .. } = before.remove(index).kind {
                *arg = value;
            }
        }
    }

    /// Runs the last line locally and joins workers in source order.
    pub(super) fn threads(
        &mut self,
        jobs: &'a [Line],
        mut calls: Vec<Expr>,
        prepared: Vec<Stmt>,
        raw: Vec<String>,
    ) -> Vec<Stmt> {
        let Some(last) = calls.pop() else { return vec![] };
        let position = (self.span, self.number);
        let mut outputs = self.in_block(jobs, false);
        (self.span, self.number) = position;
        let mut names = Vec::new();
        for (job, result) in jobs.iter().zip(raw) {
            let rename = match job.step {
                Step::Try { into: Some(slot), .. } => Some(self.names.of(slot)),
                _ => None,
            };
            names.push(binding(&mut outputs, result, rename));
        }

        let value = if calls.is_empty() {
            Expr::Tuple(vec![last])
        } else {
            self.scoped(jobs, calls, last, &names)
        };

        for (job, name) in jobs.iter().zip(&mut names) {
            if let Step::Call { into: None, .. } = job.step {
                outputs.retain(
                    |out| !matches!(&out.kind, StmtKind::Value(Expr::Name(raw)) if raw == name),
                );
                *name = "_".into();
            }
            if let Step::Call { into: Some(i), .. } = job.step {
                if self.unread[i] && *name == self.names.of(i) {
                    *name = "_".into();
                }
            }
        }

        let name = match names.as_slice() {
            [one] => format!("({one},)"),
            _ => format!("({})", names.join(", ")),
        };
        let value = Some(Expr::block(prepared, value));
        let let_group = StmtKind::Let { mutable: false, name, ty: None, value };
        outputs.insert(0, self.at_hand(let_group));
        outputs
    }

    /// A scope that lends the prepared arguments to workers until all results are ready.
    fn scoped(&mut self, jobs: &[Line], calls: Vec<Expr>, last: Expr, names: &[String]) -> Expr {
        self.needs(Helper::Gate);
        let (scope, gate, local) = self
            .jobs
            .scope
            .get_or_insert_with(|| {
                (self.names.fresh("scope"), self.names.fresh("gate"), self.names.fresh("last"))
            })
            .clone();
        let new = Expr::Call { function: "crn::Gate::new".into(), args: vec![] };
        let mut body = vec![self.at_hand(held(gate.clone(), new))];
        let mut tuple = Vec::new();

        for ((job, call), name) in jobs.iter().zip(calls).zip(names) {
            let location = Expr::Text(self.places.said(job.span));
            let delivered = self.delivered(job);
            let call = if delivered { self.send_error(job, call) } else { call };
            let closure = Expr::Closure { params: vec![], value: Box::new(call) };
            let args = vec![Expr::name(&scope), location, closure];
            let start = Expr::name(&gate).method("start", args);
            let handle = name.trim_start_matches("mut ");
            let kind = held(handle.to_owned(), start);
            body.push(Stmt { kind, span: job.span });

            let result = Expr::name(handle).method("join", vec![]);
            tuple.push(if delivered { self.receive_error(result) } else { result });
        }

        let open = Expr::name(&gate).method("open", vec![]);
        body.push(self.at_hand(StmtKind::Value(open)));
        let span = jobs.last().map_or(self.span, |job| job.span);
        tuple.push(Expr::name(&local));
        body.push(Stmt { kind: held(local, last), span });
        body.push(self.at_hand(StmtKind::Last(Expr::Tuple(tuple))));
        let run = Expr::Function { params: vec![scope], gives: None, body };
        Expr::call("std::thread::scope", run)
    }
}

/// A local that gets its type from the call that makes it.
fn held(name: String, value: Expr) -> StmtKind {
    StmtKind::Let { mutable: false, name, ty: None, value: Some(value) }
}

/// The name for a joined result: its last one, if it needs no conversion.
fn binding(outputs: &mut Vec<Stmt>, raw: String, preferred: Option<&str>) -> String {
    let Some(at) = outputs.iter().position(|stmt| {
        matches!(&stmt.kind, StmtKind::Let { value: Some(Expr::Name(value)), .. } if *value == raw)
    }) else { return raw };
    if let Some(var) = preferred {
        if let StmtKind::Let { value, .. } = &mut outputs[at].kind {
            *value = Some(Expr::name(var));
        }
        return var.to_owned();
    }

    let StmtKind::Let { name, mutable, .. } = outputs.remove(at).kind else { return raw };
    if mutable {
        format!("mut {name}")
    } else {
        name
    }
}
