//! Prove the use of each borrowed input before choosing a worker entry.

use std::collections::{BTreeMap, BTreeSet};

use crate::contracts::Use;
use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::{Graph, Lends, Summaries, Uses, Want};
use crate::program::{Comparison, Mode};
use crate::steps::{Body, Does, Kind as Storage, Line, Make, Slot, Step};
use crate::types::Type;

/// Arguments whose data may be borrowed for a worker call, including the receiver at zero.
#[derive(Default)]
pub(super) struct Loans {
    allowed: Lends,
    changes: BTreeMap<String, BTreeSet<usize>>,
}

impl Loans {
    /// Only remove permissions. Mutual recursion therefore converges without visiting call stacks.
    pub fn infer(bodies: &[(String, Body)], summaries: &Summaries, mut allowed: Lends) -> Self {
        let mut changes = BTreeMap::new();
        for (name, summary) in summaries {
            changes.insert(name.clone(), summary.changes.keys().copied().collect());
        }

        let mut calls = Vec::new();
        for (name, body) in bodies {
            let Some(inputs) = allowed.get_mut(name) else { continue };
            for line in Graph::new(body).lines {
                for (id, how) in Uses::of(body, &line.step).wants {
                    if !inputs.contains(&id) {
                        continue;
                    }

                    let changes = body.slots[id].given == Some(Mode::Mutable);
                    if let Some((target, args)) = named(&line.step) {
                        for (pos, _) in args.iter().enumerate().filter(|(_, var)| **var == id) {
                            calls.push((name, id, target.clone(), pos));
                        }
                    } else if !readable(body, line, id, how, changes) {
                        inputs.remove(&id);
                    }
                }
            }
        }

        loop {
            let mut changed = false;
            for (name, id, target, pos) in &calls {
                if !allowed.get(target).is_some_and(|set| set.contains(pos)) {
                    changed |= allowed.get_mut(*name).is_some_and(|set| set.remove(id));
                }
            }
            if !changed {
                return Self { allowed, changes };
            }
        }
    }

    /// An immutable reader also needs evidence that the function does not write the input.
    pub fn allows(&self, name: &str, at: usize, exclusive: bool) -> bool {
        self.allowed.get(name).is_some_and(|set| set.contains(&at))
            && (exclusive || !self.changes.get(name).is_some_and(|set| set.contains(&at)))
    }

    /// Check the materialized reader slots, before emitting any worker-specific body.
    pub fn wrong(&self, bodies: &[(String, Body)]) -> Vec<Diagnostic> {
        let mut errors = vec![];
        for (_, body) in bodies {
            let borrowed =
                |slot: &Storage| matches!(slot, Storage::Reading | Storage::WorkerRecord);
            if !body.slots.iter().any(|s| borrowed(&s.kind)) {
                continue;
            }

            for line in Graph::new(body).lines {
                for (id, how) in Uses::of(body, &line.step).wants {
                    let slot = &body.slots[id];
                    if !borrowed(&slot.kind) {
                        continue;
                    }

                    let exclusive = slot.kind == Storage::WorkerRecord;
                    let error = if let Some((name, args)) = named(&line.step) {
                        let allowed = args
                            .iter()
                            .enumerate()
                            .filter(|(_, slot)| **slot == id)
                            .all(|(at, _)| self.allows(&name, at, exclusive));

                        if allowed {
                            continue;
                        }
                        format!("`{name}` may keep or change this input while a worker is using it; wait for the worker first")
                    } else {
                        if readable(body, line, id, how, exclusive) {
                            continue;
                        }
                        "this input is in use by a worker; read its contents here or wait for the worker first".into()
                    };

                    errors.push(Diagnostic::new(Kind::Type, line.span, error));
                    break;
                }
            }
        }
        errors
    }
}

/// The signature's numbering includes `self`, exactly as in the effect summaries.
fn named(step: &Step) -> Option<(String, &[Slot])> {
    let (Step::Call { does, args, .. } | Step::Try { does, args, .. }) = step else { return None };
    Some((does.name()?, args))
}

/// Only projections, known operations on contents, and the compiler's own handoffs are permitted.
fn readable(body: &Body, line: &Line, id: Slot, how: Want, exclusive: bool) -> bool {
    match &line.step {
        Step::Name { place, .. } => place.root == id && !place.path.is_empty(),
        Step::Put { place, .. } => exclusive && place.root == id && !place.path.is_empty(),
        Step::Make { what: Make::Closure { once: true, .. }, .. } => exclusive,
        Step::Make { into, what: Make::Tuple(items) } if exclusive => {
            let Type::Tuple(parts) = &body.slots[*into].ty else { return false };
            items.iter().zip(parts).all(|(&i, ty)| i != id || matches!(ty, Type::Own(_)))
        }

        Step::Call { does, .. } | Step::Try { does, .. } => match does.itself() {
            Does::Compare(Comparison::Is | Comparison::IsNot) => false,

            Does::Builtin(_)
            | Does::Part(_)
            | Does::Count
            | Does::Truth
            | Does::Compare(_)
            | Does::Contains
            | Does::Format(_)
            | Does::Slice { .. } => {
                matches!(how, Want::Use(Use::Look))
                    || exclusive && matches!(how, Want::Use(Use::Change))
            }

            Does::HandsOver => exclusive,
            _ => false,
        },
        _ => false,
    }
}
