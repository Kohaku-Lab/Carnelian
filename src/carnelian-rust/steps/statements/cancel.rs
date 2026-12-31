//! Async functions that may have to unwind an entered scope on cancellation.

use std::collections::BTreeSet;

use crate::steps::{Body, Does, Line, Step};

/// The functions that a waiting group may call directly or through another function.
pub fn cancellable(bodies: &[(String, Body)], needs: &mut crate::program::Needs) {
    for (name, body) in bodies {
        waits(&body.lines, false, &mut needs.cancellable);
        let mut calls = BTreeSet::new();
        waits(&body.lines, true, &mut calls);
        if !calls.is_empty() {
            needs.waits.insert(name.clone(), calls);
        }
    }
    needs.follow_waits();
}

/// Each grouped call that can itself wait for another call.
fn waits(lines: &[Line], inside: bool, selected: &mut BTreeSet<String>) {
    for line in lines {
        let group = matches!(line.step, Step::Together(_) | Step::Batch { .. });
        for inner in line.step.below() {
            waits(inner, inside || group, selected);
        }

        if inside {
            let does = match &line.step {
                Step::Call { does, .. } | Step::Try { does, .. } => does,
                _ => continue,
            };
            if let Does::Await(one) = does {
                if let Some(name) = one.name() {
                    selected.insert(name.rsplit("::").next().unwrap_or(&name).to_owned());
                }
            }
        }
    }
}
