//! Values held by a request before its first poll or during a suspension.

use std::collections::BTreeSet;

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::{backwards, Graph, Reach, Uses};
use crate::program::Program;
use crate::steps::{Body, Does, Step};

/// Checks the initial request and every suspended call in a handler's future.
pub(super) fn check(
    program: &Program,
    reach: &Reach,
    bodies: &[(String, Body)],
    out: &mut Vec<Diagnostic>,
) {
    let mut visited = BTreeSet::new();
    for name in program.handlers.keys() {
        let Some(f) = program.functions.iter().find(|f| &f.name == name) else { continue };
        for param in &f.params {
            let Some(wrapper) = param.ty.foreign() else { continue };
            for part in &wrapper.args {
                if let Some(bad) = super::local(reach, part, true) {
                    let message = format!(
                        "`{bad}` in `{}` cannot travel in a request; use a data field",
                        param.name
                    );
                    out.push(Diagnostic::new(Kind::Type, f.span, message));
                }
            }
        }
        waits(program, name, bodies, reach, &mut visited, out);
    }
}

/// A local extractor survives until the handler exits, even after its last explicit use.
fn reason(name: &str, extractor: bool) -> String {
    let remedy = if extractor {
        "move the wait outside this handler"
    } else {
        "finish using it before waiting"
    };
    format!("`{name}` stays local to one thread but this handler holds it across `await`; {remedy}")
}

/// Names a value needed by a suspended call, including uses in cleanup.
fn waits(
    program: &Program,
    name: &str,
    bodies: &[(String, Body)],
    reach: &Reach,
    visited: &mut BTreeSet<String>,
    out: &mut Vec<Diagnostic>,
) {
    if !visited.insert(name.to_owned()) {
        return;
    }
    let Some((_, body)) = bodies.iter().find(|(key, _)| key == name) else { return };
    let graph = Graph::new(body);
    let uses: Vec<_> = graph.lines.iter().map(|l| Uses::of(body, &l.step)).collect();

    let live = backwards(&graph, body.slots.len(), |at, row| {
        for (i, _) in &uses[at].fills {
            row[*i] = false;
        }
        for (i, _) in &uses[at].wants {
            row[*i] = true;
        }
    });

    for line in &graph.lines {
        if !line.step.waits() {
            continue;
        }
        let step = &uses[line.number];
        if let Step::Call { does, .. } | Step::Try { does, .. } = &line.step {
            if let Does::Function { name: callee, .. } = does.itself() {
                waits(program, callee, bodies, reach, visited, out);
            }
        }

        let keep = |i: usize| {
            step.wants.iter().any(|(s, _)| *s == i)
                || live[line.number][i] && !step.fills.iter().any(|(s, _)| *s == i)
        };

        for (i, slot) in body.slots.iter().enumerate() {
            let held = slot.given.is_some()
                && !slot.is_own
                && program.handlers.contains_key(name)
                && slot.ty.foreign().is_some_and(|f| !f.stored.is_empty());
            if (!keep(i) && !held) || super::local(reach, &slot.ty, slot.is_own).is_none() {
                continue;
            }

            let what = slot.name.clone().unwrap_or_else(|| slot.ty.to_string());
            let message = reason(&what, held);
            out.push(Diagnostic::new(Kind::Type, line.span, message));
            break;
        }
    }
}
