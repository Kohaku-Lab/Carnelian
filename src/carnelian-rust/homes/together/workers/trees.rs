//! Origins of all the objects in a worker's successful results.

use std::collections::{BTreeMap, BTreeSet};

use crate::contracts::{Gives, Use};
use crate::homes::together::local;
use crate::homes::together::workers::paths::{action, independent_items, observes, scalar, Action};
use crate::homes::together::workers::stores::Stores;
use crate::homes::{operation, Reach, Summary};
use crate::program::Program;
use crate::source::Span;
use crate::steps::{Body, Line, Make, Slot, Step, Way};

/// The expression that prevents a handoff, with the reason and a way to avoid it.
pub(super) struct Conflict {
    pub span: Span,
    pub reason: String,
    pub repair: &'static str,
}

/// The parts of a result and the paths used to fill them.
#[derive(Default)]
pub(super) struct Members {
    pub owned: BTreeSet<Slot>,
    pub projected: BTreeMap<Slot, Option<usize>>,
    pub late: BTreeSet<Slot>,
}

/// A worker can return only data made here that it did not leave in someone else's hands.
pub(super) fn independent(
    program: &Program,
    body: &Body,
    reach: &Reach,
    lines: &[Line],
    summary: Option<&Summary>,
    site: Span,
) -> Result<Members, Conflict> {
    let stores = Stores::new(program, body);
    let mut proof = Origins {
        body,
        reach,
        stores: &stores,
        first: lines.first().map_or(0, |line| line.number),
        taken: BTreeMap::new(),
        members: Members::default(),
    };

    let mut returned = None;
    for (slot, span) in exits(lines) {
        proof.taken.clear();
        proof.visit(slot, "result".to_owned(), span)?;
        returned = Some(span);
    }
    proof.projections();
    proof.private()?;
    proof.members.late =
        stores.delayed(body, &proof.members.projected).map_err(|line| Conflict {
            span: line.span,
            reason: "this use can change the object before the update".into(),
            repair: "finish changing it before the update, or run the calls in order",
        })?;

    let shared = summary.is_some_and(|one| {
        let kept = |slot| one.keeps.values().any(|owner| owner.endpoints.contains(slot));
        !one.gives.is_nobodys() || one.gives.endpoints.iter().any(kept)
    });
    if returned.is_none() || shared {
        return Err(Conflict {
            span: returned.unwrap_or(site),
            reason: "someone outside this job may still have part of the result".into(),
            repair: "return data made in the job, or call the function in a loop",
        });
    }
    Ok(proof.members)
}

/// The ways back to the caller, excluding the returns of other functions.
fn exits(lines: &[Line]) -> Vec<(Slot, Span)> {
    let mut todo = vec![lines];
    let mut values = Vec::new();

    while let Some(block) = todo.pop() {
        for line in block {
            if let Step::Leave { to: Way::Caller, with: Some(slot) } = line.step {
                values.push((slot, line.span));
            }
            if !matches!(line.step, Step::Make { what: Make::Closure { .. }, .. }) {
                todo.extend(line.step.below());
            }
        }
    }
    values
}

/// Every object has a creation site, and at most one place in each successful result.
struct Origins<'a> {
    body: &'a Body,
    reach: &'a Reach,
    stores: &'a Stores<'a>,
    first: usize,
    taken: BTreeMap<Slot, String>,
    members: Members,
}

impl Origins<'_> {
    /// Resolve the route to the object before claiming its place in the result.
    fn visit(&mut self, slot: Slot, path: String, at: Span) -> Result<(), Conflict> {
        let value = &self.body.slots[slot];
        if local(self.reach, &value.ty, value.is_own).is_none() {
            return Ok(());
        }
        let unknown = |span| Conflict {
            span,
            reason: format!("`{path}` may still belong to someone outside this job"),
            repair: "make a new value here, or run the calls in order",
        };

        let route = self.stores.paths.chain(slot).ok_or_else(|| unknown(at))?;
        let object = self.stores.paths.birth(slot);
        if let Some(other) = self.taken.insert(object, path.clone()) {
            return Err(Conflict {
                span: at,
                reason: format!("`{other}` and `{path}` point to the same object"),
                repair: "make a separate one for each in the job or run the calls in order",
            });
        }

        if self.body.slots[object].given.is_some() {
            return Err(unknown(at));
        }
        let Some(&[line]) = self.stores.definitions.get(&object).map(Vec::as_slice) else {
            return Err(unknown(at));
        };
        if line.number < self.first {
            return Err(unknown(at));
        }

        self.members.owned.extend(route);
        let initial = match action(&line.step) {
            Action::Fresh(parts) => parts,
            Action::Operation if independent_items(self.body, &line.step) => Vec::new(),
            Action::Forward(_)
            | Action::Project(..)
            | Action::Return
            | Action::Unknown
            | Action::Exchange(..)
            | Action::Operation => return Err(unknown(line.span)),
        };
        self.contents(object, &path, line, initial)
    }

    /// Initial fields and later insertions feed the same tree.
    fn contents(
        &mut self,
        object: Slot,
        path: &str,
        line: &Line,
        initial: Vec<Slot>,
    ) -> Result<(), Conflict> {
        let mut edges = initial.into_iter().map(|part| (part, line)).collect::<Vec<_>>();
        for &at in self.stores.writes.get(&object).into_iter().flatten() {
            let store = self.stores.graph.lines[at];
            edges.extend(self.stores.changes[&at].kept.iter().map(|part| (*part, store)));
        }

        for (index, &(part, store)) in edges.iter().enumerate() {
            if self.local_part(part) && self.stores.repeats(store.number, part) {
                return Err(self.reused(part, store, true));
            }
            self.visit(part, format!("{path}[{index}]"), store.span)?;
        }
        Ok(())
    }

    /// A value with its own identity needs a transfer, not a scalar copy.
    fn local_part(&self, slot: Slot) -> bool {
        let kept = &self.body.slots[slot];
        local(self.reach, &kept.ty, kept.is_own).is_some()
    }

    /// The paths still usable through the owner while building the result.
    fn projections(&mut self) {
        let paths = &self.stores.paths;
        for (&temp, source) in &paths.scratch {
            if self.members.owned.contains(source) {
                self.members.owned.insert(temp);
            }
        }
        for slot in paths.borrows(&self.members.owned) {
            self.members.projected.insert(slot, paths.fields.get(&slot).copied());
        }
    }

    /// A second use of an object whose ownership has already moved.
    fn reused(&self, slot: Slot, later: &Line, repeated: bool) -> Conflict {
        let name = self.body.slots[slot].name.as_deref().unwrap_or("item");
        let (reason, repair) = if repeated {
            (
                format!("the loop can put the same `{name}` in the result more than once"),
                "make a new item inside the loop on each round, or run the calls in order",
            )
        } else {
            (
                format!("`{name}` is used here after it was handed over"),
                "finish using the item before handing it over, or run the calls in order",
            )
        };

        Conflict { span: later.span, reason, repair }
    }

    /// Only the destination may provide access after a handoff.
    fn handoff(&self, parts: &[Slot], line: &Line) -> Result<(), Conflict> {
        for &part in parts {
            if self.local_part(part) {
                if let Some(later) = self.stores.later(line.number, part) {
                    return Err(self.reused(part, later, self.stores.repeats(line.number, part)));
                }
            }
        }
        Ok(())
    }

    /// Values in the tree and temporary ways of looking inside it.
    fn member(&self, slot: Slot) -> bool {
        self.members.owned.contains(&slot) || self.members.projected.contains_key(&slot)
    }

    /// Every use of an object must either transfer it or leave it with its existing owner.
    fn private(&self) -> Result<(), Conflict> {
        for &line in &self.stores.graph.lines {
            let uses = &self.stores.uses[line.number];
            if !uses.wants.iter().any(|(slot, _)| self.member(*slot) && self.local_part(*slot)) {
                continue;
            }
            let owned = uses.fills.iter().any(|(s, _)| self.members.owned.contains(s));
            let loan = uses.fills.iter().any(|(s, _)| self.members.projected.contains_key(s));

            let allowed = match action(&line.step) {
                Action::Return => true,
                Action::Forward(part) => {
                    self.handoff(&[part], line)?;
                    owned
                }
                Action::Fresh(parts) => {
                    self.handoff(&parts, line)?;
                    owned
                }

                Action::Exchange(a, b) => self.member(a) && self.member(b),
                Action::Project(..) => loan,
                Action::Operation => self.operation(line)?,
                Action::Unknown => false,
            };

            if !allowed {
                return Err(Conflict {
                    span: line.span,
                    reason: "this use may leave part of the result outside the job".into(),
                    repair: "keep the result local to the job, or run the calls in order",
                });
            }
        }
        Ok(())
    }

    /// A change to a member or an observation that cannot keep anything.
    fn operation(&self, line: &Line) -> Result<bool, Conflict> {
        if let Some(change) = self.stores.changes.get(&line.number) {
            if self.member(change.target) {
                self.handoff(&change.kept, line)?;
                return Ok(change
                    .kept
                    .iter()
                    .all(|s| !self.local_part(*s) || self.members.owned.contains(s)));
            }
        }

        let (Step::Call { does, args, into } | Step::Try { does, args, into, .. }) = &line.step
        else {
            return Ok(false);
        };
        let Some(row) = operation(self.body, does, args, *into) else { return Ok(false) };
        if !row.borrows.is_empty() {
            return Ok(false);
        }

        let plain = into.is_some_and(|s| scalar(&self.body.slots[s].ty))
            || independent_items(self.body, &line.step);
        let value = !row.shares && matches!(row.gives, Gives::Value | Gives::Nothing);
        Ok(args.iter().enumerate().all(|(at, &slot)| {
            let ty = &self.body.slots[slot].ty;
            !self.member(slot)
                || row.use_of(at) == Use::Look
                    && (value && local(self.reach, ty, true).is_none()
                        || plain && observes(ty, row.runs))
        }))
    }
}
