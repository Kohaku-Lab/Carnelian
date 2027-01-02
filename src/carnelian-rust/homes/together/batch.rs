//! Checks the inputs, outputs and captures of a concurrent comprehension.

use std::collections::BTreeSet;

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::{Reach, Uses};
use crate::program::Program;
use crate::steps::{Body, Does, Line, Step};
use crate::types::Type;

/// Whether the function has jobs that leave the current thread.
pub fn crosses(lines: &[Line]) -> bool {
    lines.iter().any(|line| {
        let direct = match &line.step {
            Step::Batch { waits, .. } => !waits,
            Step::Together(jobs) => jobs.len() > 1 && !line.step.waits(),
            _ => false,
        };
        direct || line.step.below().into_iter().any(crosses)
    })
}

/// A diagnostic for an input that cannot leave the caller or a capture shared by writers.
pub(super) fn blocked(
    program: &Program,
    reach: &Reach,
    body: &Body,
    line: &Line,
) -> Option<Diagnostic> {
    let Step::Batch { input, params, work, into, waits } = &line.step else { return None };
    let forbidden = |ty| {
        let text = format!(
            "`{ty}` cannot cross threads; make independent data inside each job or use a loop"
        );
        Diagnostic::new(Kind::Type, line.span, text)
    };

    if !waits {
        for index in [input, into] {
            if let Some(bad) = super::local(reach, &body.slots[*index].ty, true) {
                return Some(forbidden(bad));
            }
        }
    }

    if !waits {
        let mut failures = Vec::new();
        crate::steps::row_failures(work, &mut failures);
        for job in failures {
            if let Some(issue) = super::causes::blocked(program, body, job) {
                return Some(issue);
            }
        }
    }

    let mut internal: BTreeSet<_> = params.iter().copied().collect();
    internal.insert(*into);
    for job in work {
        let uses = Uses::of(body, &job.step);
        for (at, (i, want)) in uses.wants.into_iter().enumerate() {
            let slot = &body.slots[i];
            if i == *into || internal.contains(&i) && !params.contains(&i) {
                continue;
            }

            if slot.ty.can_change() && super::overlap::writes(&job.step, at, want) {
                let text = "this job changes a possibly shared value; use a loop instead";
                return Some(Diagnostic::new(Kind::Type, job.span, text));
            }
            let called = matches!(job.step, Step::Call { does: Does::Value(_), .. }) && at == 0;
            if *waits || called || matches!(slot.ty, Type::Function(_)) && params.contains(&i) {
                continue;
            }

            if let Some(bad) = super::local(reach, &slot.ty, slot.is_view || slot.is_own) {
                return Some(forbidden(bad));
            }
        }
        internal.extend(uses.fills.into_iter().map(|(slot, _)| slot));
    }
    None
}
