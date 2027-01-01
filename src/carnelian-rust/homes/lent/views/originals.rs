//! A last use can transfer an original, but not another handle or a copy of borrowed data.

use std::collections::{BTreeMap, BTreeSet};

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::{effects, homes, Graph, Held, Homes, Reach};
use crate::program::Program;
use crate::steps::{Body, Does, Line, Link, Make, Slot, Step};

/// Check the representation chosen for the steps that implement inferred transfers.
pub fn wrong(program: &Program, bodies: &[(String, Body)], reach: &Reach) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    if program.originals.is_empty() {
        return found;
    }
    let mut all = None;

    for (name, body) in bodies {
        let graph = Graph::new(body);
        let mut at = BTreeMap::new();
        for line in &graph.lines {
            let Some((does, args)) = call(&line.step) else { continue };
            let Some(callee) = does.name() else { continue };
            if let Some(params) = program.originals.get(&callee) {
                for (pos, why) in params {
                    if let Some(slot) = args.get(*pos) {
                        at.insert(*slot, why);
                    }
                }
            }
        }

        let received = program.originals.get(name);
        if at.is_empty() && received.is_none() {
            continue;
        }
        let chosen = homes(body, reach, all.get_or_insert_with(|| effects(bodies, reach)));

        for line in &graph.lines {
            let Step::Call { into: Some(into), does: Does::HandsOver, args } = &line.step else {
                continue;
            };
            let related = aliases(&graph.lines, args[0]);
            let from =
                || received?.iter().find(|(slot, _)| related.contains(slot)).map(|(_, why)| why);
            let Some(why) = at.get(into).copied().or_else(from) else { continue };

            if !exclusive(&chosen, &related, line) {
                let message =
                    format!("`{why}` needs the original, but another name may still hold it");
                let wrong = Diagnostic::new(Kind::Type, line.span, message);
                found.push(wrong.or("give it a separate value", "other = ..."));
            }
        }
    }
    found
}

/// A call including a possible failure or an awaited method.
fn call(step: &Step) -> Option<(&Does, &[Slot])> {
    match step {
        Step::Call { does, args, .. } | Step::Try { does, args, .. } => Some((does, args)),
        _ => None,
    }
}

/// Names for this value, including the local name that receives an owned argument.
fn aliases(lines: &[&Line], original: Slot) -> BTreeSet<Slot> {
    let mut slots = BTreeSet::from([original]);
    loop {
        let before = slots.len();
        for line in lines {
            let Some((a, b)) = alias(&line.step) else { continue };
            if slots.contains(&a) || slots.contains(&b) {
                slots.extend([a, b]);
            }
        }

        if before == slots.len() {
            return slots;
        }
    }
}

/// Only an intact value can pass between these slots.
fn alias(step: &Step) -> Option<(Slot, Slot)> {
    match step {
        Step::Name { into, place } if matches!(place.path.as_slice(), [] | [Link::Known]) => {
            Some((*into, place.root))
        }
        Step::Put { place, from } if place.path.is_empty() => Some((place.root, *from)),
        Step::Make { into, what: Make::Some(from) } => Some((*into, *from)),
        Step::Call { into: Some(into), does: Does::Holds, args } => Some((*into, args[0])),
        _ => None,
    }
}

/// A pointer whose other handles might still be alive must not reach a runtime uniqueness check.
fn exclusive(chosen: &Homes, related: &BTreeSet<Slot>, line: &Line) -> bool {
    let [(_, mode)] = chosen.held[line.number].as_slice() else { return false };
    match mode {
        Held::Move => true,
        Held::TakeOut => {
            !chosen.held.iter().flatten().any(|(slot, held)| {
                related.contains(slot) && matches!(held, Held::Point | Held::Copy)
            })
        }
        _ => false,
    }
}
