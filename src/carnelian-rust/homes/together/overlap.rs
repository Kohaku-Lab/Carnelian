//! Names that may reach a common part of two different jobs.

use std::collections::BTreeSet;

use crate::contracts::Use;
use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::{Graph, Uses, Want};
use crate::steps::{Body, Does, Line, Make, Slot, Step};
use crate::types::builtins::Method;
use crate::types::Type;

/// Which names can refer to parts of one another, including through call results and closures.
struct Links(Vec<BTreeSet<Slot>>);

impl Links {
    /// Every mutable input that can reach a slot, across branches and loop iterations.
    fn build(body: &Body) -> Self {
        let mut all = Self((0..body.slots.len()).map(|slot| BTreeSet::from([slot])).collect());
        while all.extend(body, &body.lines) {}
        all
    }

    /// A pass over assignments and calls that can give another name to a mutable value.
    fn extend(&mut self, body: &Body, lines: &[Line]) -> bool {
        let mut more = false;
        for line in lines {
            for below in line.step.below() {
                more |= self.extend(body, below);
            }

            if let Step::Call { does, .. } | Step::Try { does, .. } = &line.step {
                if let Does::Crate(call) = does.itself() {
                    if call.independent_result() || call.transient_io() {
                        continue;
                    }
                }
            }

            let usage = Uses::of(body, &line.step);
            let mut targets: Vec<_> = usage.fills.iter().map(|(slot, _)| *slot).collect();

            let mut sources = BTreeSet::new();
            for &(slot, want) in &usage.wants {
                if matches!(want, Want::Use(Use::Change)) {
                    targets.push(slot);
                }
                if body.slots[slot].ty.can_observe_changes() {
                    sources.extend(self.0[slot].iter().copied());
                }
            }

            for target in targets {
                let n = self.0[target].len();
                self.0[target].extend(&sources);
                more |= n != self.0[target].len();
            }
        }
        more
    }
}

/// A shallow copy only breaks links when the elements have no handles of their own.
fn separate(body: &Body, step: &Step) -> bool {
    let Step::Call { does, into: Some(slot), .. } = step else { return false };
    if !matches!(does.itself(), Does::Part(Method::Copy) | Does::Slice { .. }) {
        return false;
    }
    let item = match &body.slots[*slot].ty {
        Type::List(t) | Type::Dict(_, t) | Type::Set(t) => t,
        _ => return false,
    };
    !item.has(&|t| t.can_change() || matches!(t, Type::Function(_)))
}

/// Collection owners handed to tasks and once-only thread callbacks.
fn transfers(lines: &[Line], into: &mut BTreeSet<Slot>) {
    for line in lines {
        match &line.step {
            Step::Make { what: Make::Closure { captures, once: true, .. }, .. } => {
                into.extend(captures)
            }
            Step::Call { does: Does::Deferred(..) | Does::SharedOwner, args, .. } => {
                into.extend(args)
            }
            _ => (),
        }

        for below in line.step.below() {
            transfers(below, into);
        }
    }
}

/// The other live handles that would prevent moving a whole collection to a worker.
pub(super) fn transfers_to_tasks(body: &Body, out: &mut Vec<Diagnostic>) {
    let mut moved = BTreeSet::new();
    transfers(&body.lines, &mut moved);
    moved.retain(|&i| {
        let value = &body.slots[i];
        value.is_own && (value.ty.is_container() || matches!(value.ty, Type::Class(..)))
    });
    if moved.is_empty() {
        return;
    }
    let graph = Graph::new(body);
    let uses: Vec<_> = graph.lines.iter().map(|line| Uses::of(body, &line.step)).collect();
    let before = graph.before();
    let paths = Paths { body, graph: &graph, before, uses };

    for line in &graph.lines {
        let Step::Call { does: Does::HandsOver, into: Some(into), args } = &line.step else {
            continue;
        };
        if !moved.contains(into) {
            continue;
        }
        let [from] = args.as_slice() else { continue };
        let sources = paths.origins(*from, line.number);
        let other = body.slots.iter().enumerate().find(|(i, slot)| {
            *i != *into
                && *i != *from
                && holds(&slot.ty)
                && (slot.name.is_some() || paths.read_later(*i, line.number))
                && !paths.origins(*i, line.number).is_disjoint(&sources)
        });

        if let Some((_, slot)) = other {
            let name = body.slots[*from].name.as_deref().unwrap_or("this collection");
            let held = slot.name.as_deref().unwrap_or("another value");
            let why = format!("`{name}` must go with the task but `{held}` still holds it; make a separate copy with `{name}.copy()` before starting the task");
            out.push(Diagnostic::new(Kind::Type, line.span, why));
        }
    }
}

/// Statements immediately before and after a collection transfer.
struct Paths<'a> {
    body: &'a Body,
    graph: &'a Graph<'a>,
    before: Vec<Vec<usize>>,
    uses: Vec<Uses>,
}

/// A value that may itself hold a reference to a mutable collection.
fn holds(ty: &Type) -> bool {
    ty.has(&|t| t.can_change() || matches!(t, Type::Function(_)))
}

impl Paths<'_> {
    /// Whether this version of a binding is read before it is overwritten.
    fn read_later(&self, slot: Slot, at: usize) -> bool {
        let mut seen = BTreeSet::new();
        let mut todo = self.graph.next[at].clone();
        while let Some(line) = todo.pop() {
            if !seen.insert(line) {
                continue;
            }

            let uses = &self.uses[line];
            if uses.wants.iter().any(|(i, _)| *i == slot) {
                return true;
            }
            if !uses.fills.iter().any(|(i, _)| *i == slot) {
                todo.extend(&self.graph.next[line]);
            }
        }
        false
    }

    /// Reaching definitions of a value and anything stored in it up to this point.
    fn origins(&self, slot: Slot, at: usize) -> BTreeSet<(usize, Slot)> {
        let mut seen = BTreeSet::new();
        let mut origins = BTreeSet::new();
        let mut todo = vec![(at, slot)];
        while let Some((at, slot)) = todo.pop() {
            if !seen.insert((at, slot)) {
                continue;
            }
            if self.before[at].is_empty() {
                origins.insert((usize::MAX, slot));
            }

            for &line in &self.before[at] {
                let uses = &self.uses[line];
                let filled = uses.fills.iter().any(|(i, _)| *i == slot);
                let step = &self.graph.lines[line].step;
                // A consumed binding no longer holds anything. Its destination is still traced.
                if matches!(step, Step::Call { does: Does::HandsOver, args, .. } if args.first() == Some(&slot))
                {
                    continue;
                }

                let changed = uses
                    .wants
                    .iter()
                    .enumerate()
                    .any(|(at, &(input, want))| slot == input && writes(step, at, want));
                if !filled {
                    todo.push((line, slot));
                }
                if !filled && !changed {
                    continue;
                }

                origins.insert((line, slot));
                if separate(self.body, &self.graph.lines[line].step) {
                    continue;
                }

                for &(i, _) in &uses.wants {
                    if holds(&self.body.slots[i].ty) {
                        todo.push((line, i));
                    }
                }
            }
        }
        origins
    }
}

/// Whether a job can change an argument or take it from its owner.
pub(super) fn writes(step: &Step, at: usize, want: Want) -> bool {
    let does = match step {
        Step::Call { does, .. } | Step::Try { does, .. } => does.itself(),
        _ => return false,
    };

    does.changes().contains(&at)
        || matches!(does.itself(), Does::Crate(call) if at == 0 && call.writes_atomic())
        || matches!(want, Want::Use(how) if how.exclusive())
}

/// A pair of jobs that cannot be proved independent.
pub(super) fn conflict(body: &Body, jobs: &[Line], preparing: &[Line]) -> Option<Diagnostic> {
    let mut uses = Vec::new();
    let mut links = None;
    for job in jobs {
        let before = preparing
            .iter()
            .filter(|one| one.span.start >= job.span.start && one.span.end <= job.span.end);

        let args = before.chain([job]).flat_map(|one| {
            Uses::of(body, &one.step)
                .wants
                .into_iter()
                .enumerate()
                .map(move |(at, (slot, want))| (slot, writes(&one.step, at, want)))
        });
        for (slot, changes) in args {
            if !body.slots[slot].ty.can_observe_changes() {
                continue;
            }

            for &(other, changed, number) in &uses {
                if number == job.number || !(changes || changed) {
                    continue;
                }

                let all = links.get_or_insert_with(|| Links::build(body));
                if !all.0[slot].is_disjoint(&all.0[other]) {
                    let name = body.slots[slot].name.as_deref().unwrap_or("this argument");
                    let text = format!(
                        "two lines may both use `{name}`, and one changes it; run them in order"
                    );
                    return Some(Diagnostic::new(Kind::Type, job.span, text));
                }
            }

            uses.push((slot, changes, job.number));
        }
    }
    None
}
