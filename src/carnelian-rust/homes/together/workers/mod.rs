//! Private entries for workers that can borrow their inputs until they finish.

use std::collections::{BTreeMap, BTreeSet};

mod forward;
mod handles;
mod loans;
mod paths;
mod results;
mod stores;
mod trees;

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::{Lends, Reach, Summaries};
use crate::program::{Expr, ExprKind, Function, Program, Stmt, StmtKind};
use crate::source::Span;
use crate::steps::{Body, Does, Make, Step};
use crate::types::Type;
use loans::Loans;

/// Fields that carry no shared objects of their own.
pub(super) fn value_field(ty: &Type) -> bool {
    paths::scalar(ty)
}

/// Whether a worker can move the data handed to a concrete error constructor.
pub(super) fn error_fields(
    program: &Program,
    reach: &Reach,
    body: &Body,
    line: &crate::steps::Line,
) -> Result<(), Option<usize>> {
    trees::fields(program, body, reach, line)
}

/// Do not duplicate any analysis for ordinary sequential code.
pub fn has_jobs(bodies: &[(String, Body)]) -> bool {
    let job = |step: &Step| {
        matches!(
            step,
            Step::Together(_)
                | Step::Batch { .. }
                | Step::Call { does: Does::Deferred(..), .. }
                | Step::Make { what: Make::Closure { once: true, .. }, .. }
        )
    };
    bodies
        .iter()
        .any(|(_, body)| crate::homes::Graph::new(body).lines.iter().any(|line| job(&line.step)))
}

/// Prove lifetimes on the original program, then choose private entries only for eligible loans.
pub fn specialize(
    program: &mut Program,
    reach: &Reach,
    bodies: &[(String, Body)],
    summaries: &Summaries,
    mut lends: Lends,
) -> Vec<Diagnostic> {
    for f in program.functions.iter().filter(|f| f.is_async && f.decorators.is_empty()) {
        let inputs = lends.entry(f.name.clone()).or_default();
        inputs.extend(0..f.params.len());
    }

    let loans = Loans::infer(bodies, summaries, lends);
    let wrong = loans.wrong(bodies);
    if !wrong.is_empty() {
        return wrong;
    }
    let mut workers = Entries::default();
    workers.collect(program, reach, &loans);
    workers.results(program, reach, bodies, summaries);

    for (one, (_, body)) in program.functions_mut().zip(bodies) {
        workers.readers(one);
        workers.blocks(&mut one.body);
        workers.forward(one, body, false);
    }

    workers.follow(bodies);
    if !workers.rejected.is_empty() {
        return workers.rejected;
    }

    let views = workers.made.values().flat_map(|f| &f.params);
    program.needs.owns_objects |=
        views.into_iter().any(|p| p.is_view && matches!(p.ty, Type::Class(..)));
    program.functions.extend(workers.made.into_values());
    for decision in workers.costs {
        if !program.jobs.contains(&decision) {
            program.jobs.push(decision);
        }
    }
    Vec::new()
}

/// One private entry per function, independent of how many blocks need it.
#[derive(Default)]
struct Entries {
    costs: Vec<(Span, String)>,
    shared: BTreeMap<usize, Vec<(usize, Option<usize>)>>,
    names: BTreeSet<String>,
    functions: BTreeMap<String, Function>,
    made: BTreeMap<String, Function>,
    pending: Vec<String>,
    unavailable: BTreeSet<String>,
    rejected: Vec<Diagnostic>,
}

impl Entries {
    /// Report a shared allocation once, at the line that first needs it.
    fn readers(&mut self, one: &Function) {
        self.shared.clear();
        for (id, var) in one.vars.iter().enumerate() {
            for (start, end, readers) in &var.readers {
                self.shared.entry(id).or_default().push((*start, *end));
                let who = readers.join(", ");
                let name = &var.name;
                let text = format!("`{name}` is read by {who}: one Arc allocation, one handle per worker, no data copy or lock");
                self.costs.push((Span::new(*start, *start), text));
            }
        }
    }

    /// A worker carrying a shared reader does not also take the owner.
    fn moved_input(&self, input: &Expr) -> bool {
        if !input.ty.is_container() && !matches!(input.ty, Type::Class(..)) {
            return false;
        }
        let mut raw = input;
        while let ExprKind::Own(value) | ExprKind::View(value) | ExprKind::Lend(value) = &raw.kind {
            raw = value;
        }
        let Some(all) = raw.root().and_then(|id| self.shared.get(&id)) else { return true };
        !all.iter()
            .any(|(start, end)| (*start..end.unwrap_or(usize::MAX)).contains(&input.span.start))
    }

    /// Visit nested blocks without changing the evaluation order of any argument.
    fn blocks(&mut self, lines: &mut [Stmt]) {
        for line in lines {
            match &mut line.kind {
                StmtKind::Set { value, .. }
                | StmtKind::Value(value)
                | StmtKind::Return(Some(value)) => {
                    self.spawned(value);
                }

                StmtKind::Together(jobs) => {
                    for job in jobs {
                        if let StmtKind::Value(value)
                        | StmtKind::Set { value, .. }
                        | StmtKind::Unpack { value, .. } = &mut job.kind
                        {
                            self.scoped(value, true);
                        }
                    }
                }

                StmtKind::For { body, .. } | StmtKind::While { body, .. } => self.blocks(body),
                StmtKind::If { body, otherwise, .. } => {
                    self.blocks(body);
                    self.blocks(otherwise);
                }
                StmtKind::Match { arms, .. } => {
                    arms.iter_mut().for_each(|arm| self.blocks(&mut arm.body));
                }

                StmtKind::Try(one) => {
                    self.blocks(&mut one.body);
                    one.handlers.iter_mut().for_each(|handler| self.blocks(&mut handler.body));
                    self.blocks(&mut one.finally);
                }
                _ => {}
            }
        }
    }

    /// A borrowed parameter can refer to the data that moved into the thread.
    fn spawned(&mut self, value: &mut Expr) {
        let ExprKind::Rust(call) = &mut value.kind else { return };
        let crate::program::RustName::Path(path) = &call.name else { return };
        let [arg] = &mut call.args[..] else { return };

        if matches!(path.as_str(), "tokio::spawn" | "tokio::task::spawn") {
            self.scoped(arg, false);
            if let ExprKind::Call { args, returned, .. } = &arg.kind {
                let count = args.iter().filter(|input| self.moved_input(input)).count();
                self.moved(value.span, count, returned.len());
            }
            return;
        }

        if path != "std::thread::spawn" {
            return;
        }

        let ExprKind::Closure(task) = &mut arg.kind else { return };
        let Some(result) = &mut task.value else { return };
        let count = task.looks.iter().filter(|input| self.moved_input(input)).count();
        let mut returned = 0;

        if let ExprKind::Tuple(_) = &mut result.kind {
            if let Type::Tuple(tys) = &result.ty {
                returned = tys.iter().filter(|ty| matches!(ty, Type::Own(_))).count();
            }
        }
        self.moved(value.span, count, returned);
    }

    /// Only owners that a later use requires travel back with a successful result.
    fn moved(&mut self, span: Span, count: usize, returned: usize) {
        if count > 0 {
            let noun = if count == 1 { "input" } else { "inputs" };
            let text = format!("worker takes {count} {noun} by move; {returned} returned on success; no data copy or lock");
            self.costs.push((span, text));
        }
    }

    /// A synchronous scope lends its inputs. Waiting in the current task needs no new entry.
    fn scoped(&mut self, value: &mut Expr, scoped: bool) {
        let value = match &mut value.kind {
            ExprKind::Handled { call, .. } => call,
            _ => value,
        };
        if scoped {
            self.receiver(value);
        }

        let ExprKind::Call { function, args, is_async, .. } = &mut value.kind else {
            return;
        };
        if *is_async && value.ty.work_output().is_none() {
            return;
        }

        if self.unavailable.contains(function) {
            let why = format!("`{function}` needs a shared handle or may keep its input; pass independent data to the worker instead");
            self.rejected.push(Diagnostic::new(Kind::Type, value.span, why));
            return;
        }
        if !self.request(function) {
            return;
        }
        let original = &self.functions[function];
        let worker = &self.made[function];

        if scoped {
            self.costs.push((
                value.span,
                format!("`{function}` borrows data for this call; no data copy or lock"),
            ));
        }

        *function = worker.name.clone();
        for ((before, after), arg) in original.params.iter().zip(&worker.params).zip(args) {
            if !before.is_view && after.is_view && !matches!(arg.kind, ExprKind::Own(_)) {
                let raw = match &mut arg.kind {
                    ExprKind::Lend(inner) => inner.as_mut(),
                    _ => arg,
                };
                raw.kind = ExprKind::View(Box::new(raw.clone()));
            }
        }
    }
}
