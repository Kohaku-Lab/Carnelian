//! Names that may reach a common part of two different jobs.

use std::collections::BTreeSet;

use crate::contracts::Use;
use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::{Uses, Want};
use crate::steps::{Body, Does, Line, Slot, Step};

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
                if body.slots[slot].ty.can_change() {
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

/// Whether a job can change an argument or take it from its owner.
pub(super) fn writes(step: &Step, at: usize, want: Want) -> bool {
    let does = match step {
        Step::Call { does, .. } | Step::Try { does, .. } => does.itself(),
        _ => return false,
    };

    does.changes().contains(&at) || matches!(want, Want::Use(how) if how.exclusive())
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
            if !body.slots[slot].ty.can_change() {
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
