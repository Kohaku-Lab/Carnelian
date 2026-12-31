//! Which functions a group can cancel, and which keep their inputs in an iterator.

use std::collections::BTreeSet;

use crate::program::Needs;
use crate::steps::{Body, Does, Line, Step};
use crate::types::{short, Type};

/// Notes both for all functions, directly or through others.
pub fn cancellable(bodies: &[(String, Body)], needs: &mut Needs) {
    for (name, body) in bodies {
        let generic = |ty: &Type| matches!(ty, Type::Param(_));
        if body.slots.iter().any(|slot| slot.ty.has(&generic)) {
            retained(name, body, needs);
        }

        waits(&body.lines, false, &mut needs.cancellable);
        let mut calls = BTreeSet::new();
        waits(&body.lines, true, &mut calls);
        if !calls.is_empty() {
            needs.waits.insert(name.clone(), calls);
        }
    }
    needs.follow_waits();
    needs.follow_iterators();
}

/// A generic function that builds a producer, or forwards values to one.
fn retained(name: &str, body: &Body, needs: &mut Needs) {
    let iter = |ty: &Type| matches!(ty, Type::Iterator(_));
    if body.slots.iter().any(|slot| slot.ty.has(&iter)) {
        needs.retained.insert(name.to_owned());
        return;
    }

    let mut open: Vec<_> = body.lines.iter().collect();
    while let Some(line) = open.pop() {
        open.extend(line.step.below().into_iter().flatten());
        let (Step::Call { does, .. } | Step::Try { does, .. }) = &line.step else { continue };
        if let Some(callee) = does.name() {
            needs
                .iterator_callers
                .entry(short(&callee).to_owned())
                .or_default()
                .insert(name.to_owned());
        }
    }
}

/// The functions that these lines wait for. Without `inside`, only those that a group calls.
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
                    selected.insert(short(&name).to_owned());
                }
            }
        }
    }
}
