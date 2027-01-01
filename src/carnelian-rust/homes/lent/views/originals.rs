//! A last use can transfer an original, but not another handle or a copy of borrowed data.

use std::collections::{BTreeMap, BTreeSet};

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::{effects, homes, Graph, Held, Homes, Reach, Summaries};
use crate::program::Program;
use crate::steps::{Body, Does, Line, Link, Make, Slot, Step};

/// Check the representation chosen for the steps that implement inferred transfers.
pub fn wrong(
    program: &Program,
    bodies: &[(String, Body)],
    reach: &Reach,
    summaries: &Summaries,
) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    if program.originals.is_empty() {
        return found;
    }
    let mut all = None;

    for (name, body) in bodies {
        let graph = Graph::new(body);
        let at = forwarded(program, &graph);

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

            if !exclusive(&chosen, &related, line, &graph, summaries) {
                let message =
                    format!("`{why}` needs the original, but another name may still hold it");
                let wrong = Diagnostic::new(Kind::Type, line.span, message);
                found.push(wrong.or("give it a separate value", "other = ..."));
            }
        }
    }
    found
}

/// Which input slots at calls in this function need a whole value.
fn forwarded<'a>(program: &'a Program, graph: &Graph) -> BTreeMap<Slot, &'a String> {
    let mut at = BTreeMap::new();
    for line in &graph.lines {
        let Some((does, args)) = call(&line.step) else { continue };
        let Some(callee) = does.name() else { continue };
        let Some(params) = program.originals.get(&callee) else { continue };

        for (pos, why) in params {
            if let Some(slot) = args.get(*pos) {
                at.insert(*slot, why);
            }
        }
    }
    at
}

/// A call including a possible failure or an awaited method.
fn call(step: &Step) -> Option<(&Does, &[Slot])> {
    match step {
        Step::Call { does, args, .. } | Step::Try { does, args, .. } => Some((does, args)),
        _ => None,
    }
}

/// Names for this value, including the local name that receives an owned argument.
pub(super) fn aliases(lines: &[&Line], original: Slot) -> BTreeSet<Slot> {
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
fn exclusive(
    chosen: &Homes,
    related: &BTreeSet<Slot>,
    line: &Line,
    graph: &Graph,
    summaries: &Summaries,
) -> bool {
    let [(_, mode)] = chosen.held[line.number].as_slice() else { return false };
    if !matches!(mode, Held::Move | Held::TakeOut) {
        return false;
    }
    unshared(chosen, related, graph, summaries)
}

/// A move needs the only handle, whether the receiver is a crate or a consuming cursor.
pub(super) fn unshared(
    chosen: &Homes,
    related: &BTreeSet<Slot>,
    graph: &Graph,
    summaries: &Summaries,
) -> bool {
    let duplicated = chosen
        .held
        .iter()
        .flatten()
        .any(|(slot, held)| related.contains(slot) && matches!(held, Held::Point | Held::Copy));
    !duplicated
        && graph.lines.iter().all(|line| {
            !escapes(&line.step, related, summaries) && intact(line, related, chosen, summaries)
        })
}

/// Passing a reference may still let someone keep a handle in a result or a mutable argument.
fn escapes(step: &Step, related: &BTreeSet<Slot>, summaries: &Summaries) -> bool {
    let Some((does, args)) = call(step) else { return false };
    // A function value has no fixed summary. Its inputs follow the callable itself.
    if matches!(does.itself(), Does::Value(_)) {
        return args.iter().skip(1).any(|slot| related.contains(slot));
    }

    let Some(name) = does.name() else { return false };
    let taken = args.iter().enumerate().filter(|(_, slot)| related.contains(slot));
    for (at, _) in taken {
        if does.views().contains(&at) {
            continue;
        }

        let Some(one) = summaries.get(&name) else { return true };
        for held in one.keeps.values().chain([&one.gives]) {
            let points = held.all();
            let keeps =
                points.iter().any(|(owner, _)| *owner == crate::homes::owners::Owner::Param(at));
            if keeps || held.endpoints.contains(&at) {
                return true;
            }
        }
    }
    false
}

/// Extracting a field or getting a shared handle back from a call need not leave us its only owner.
fn intact(line: &Line, related: &BTreeSet<Slot>, chosen: &Homes, summaries: &Summaries) -> bool {
    match &line.step {
        Step::Name { into, place } if related.contains(into) && !place.path.is_empty() => {
            matches!(place.path.as_slice(), [Link::Known])
                && chosen.held[line.number][0].1 == Held::Move
        }

        Step::Call { into: Some(into), does, .. } | Step::Try { into: Some(into), does, .. }
            if related.contains(into) =>
        {
            if let Some(name) = does.name() {
                return summaries.get(&name).is_some_and(fresh);
            }
            matches!(does.itself(), Does::Crate(_) | Does::Holds | Does::HandsOver)
        }
        _ => true,
    }
}

/// Local endpoints left in a result are new unless the callee also stored them with a caller.
fn fresh(one: &crate::homes::Summary) -> bool {
    let local = |slot: &Slot| {
        *slot >= one.takes.len() && !one.keeps.values().any(|value| value.endpoints.contains(slot))
    };
    one.gives.is_nobodys() && one.gives.endpoints.iter().all(local)
}
