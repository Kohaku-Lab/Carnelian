//! Local names for the two sequences a template lends.

use crate::contracts::Use;
use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::choosing::{backwards, From, Graph, Uses, Want};
use crate::homes::lent::saying::said;
use crate::steps::{Body, Does, Line, Link, Slot, Step};

/// The repair for keeping a sequence after its template.
pub(super) fn borrowed(body: &Body, slot: Slot, line: &Line) -> Diagnostic {
    let name = said(body, slot).map_or_else(|| "...".to_owned(), |(name, _)| name);
    let wrong = Diagnostic::new(Kind::Type, line.span, "this sequence borrows the template");
    wrong.or("keep a list instead", format!("list({name})"))
}

/// A sequence can only be read, and needs the same template until its last use.
pub(super) fn wrong(body: &Body) -> Vec<Diagnostic> {
    let slots = body.slots.iter().enumerate();
    let all: Vec<_> = slots.filter_map(|(i, s)| s.sequence_of.map(|p| (i, p))).collect();
    if all.is_empty() {
        return Vec::new();
    }

    let graph = Graph::new(body);
    let uses: Vec<_> = graph.lines.iter().map(|line| Uses::of(body, &line.step)).collect();
    let mut numbers = vec![None; body.slots.len()];
    for (at, (slot, _)) in all.iter().enumerate() {
        numbers[*slot] = Some(at);
    }
    let live = backwards(&graph, all.len(), |i, slots| {
        uses[i].fills.iter().filter_map(|(s, _)| numbers[*s]).for_each(|s| slots[s] = false);
        uses[i].wants.iter().filter_map(|(s, _)| numbers[*s]).for_each(|s| slots[s] = true);
    });

    let parents = parents(body, &graph, &uses);
    let mut found = Vec::new();
    let mut reported = vec![false; all.len()];
    for line in &graph.lines {
        let using = &uses[line.number];
        if let Some(slot) = writes(body, line, using) {
            let name = body.slots[slot].name.as_deref().unwrap_or("...");
            let message = "the sequences of a template are read-only";
            let wrong = Diagnostic::new(Kind::Type, line.span, message);
            found.push(wrong.or("change a new list instead", format!("list({name})")));
        }

        for (at, &(slot, owner)) in all.iter().enumerate() {
            let later = live[line.number][at];
            if !reported[at] && invalid(body, line, using, slot, owner, later, &parents) {
                reported[at] = true;
                found.push(repair(body, &graph, slot, line));
            }
        }
    }
    found
}

/// Points at the original assignment, before paths merge or the source changes.
fn repair(body: &Body, graph: &Graph, slot: Slot, line: &Line) -> Diagnostic {
    let origin = graph
        .lines
        .iter()
        .find(|one| matches!(&one.step, Step::Name { into, .. } if *into == slot));
    let Some(origin) = origin else { return borrowed(body, slot, line) };
    let wrong = Diagnostic::new(Kind::Type, origin.span, "this sequence borrows the template");

    if let Step::Name { into, place } = &line.step {
        if *into == slot && body.slots[place.root].sequence_of != body.slots[slot].sequence_of {
            return wrong.or(
                "copy just the selected sequence",
                "s = list(p.values) if flag else list(q.values)",
            );
        }
    }

    let Some(name) = body.slots[slot].name.as_deref() else {
        return borrowed(body, slot, origin);
    };
    let Step::Name { place, .. } = &origin.step else { return wrong };
    let Some((of, _)) = said(body, place.root) else {
        return wrong.or("give the template a name first", "p = t\"...\"");
    };
    wrong.or("keep a list instead", format!("{name} = list({of})"))
}

/// A write through any name for a sequence, distinct from a write through one of its items.
fn writes(body: &Body, line: &Line, using: &Uses) -> Option<Slot> {
    let changes = match &line.step {
        Step::Call { does, .. } | Step::Try { does, .. } => does.changes(),
        _ => &[],
    };
    using.wants.iter().enumerate().find_map(|(at, &(slot, want))| {
        let changes = want == Want::Use(Use::Change) || changes.contains(&at);
        (changes && body.slots[slot].sequence_of.is_some()).then_some(slot)
    })
}

/// The enclosing places on which a loan depends, and names behind unwrapped options.
fn parents(body: &Body, graph: &Graph, uses: &[Uses]) -> Vec<Option<Slot>> {
    let mut above = vec![None; body.slots.len()];
    for (line, using) in graph.lines.iter().zip(uses) {
        match &line.step {
            Step::Name { into, place }
                if body.slots[*into].is_part || matches!(place.path.as_slice(), [Link::Known]) =>
            {
                above[*into] = Some(place.root)
            }

            Step::Call { does: Does::Holds, into: Some(into), args } => {
                above[*into] = Some(args[0])
            }

            _ => {
                for (into, from) in &using.fills {
                    if let From::Same(slot) = from {
                        above[*into] = Some(*slot);
                    }
                }
            }
        }
    }
    above
}

/// Whether a sequence would need two sources, or its template would no longer be there.
fn invalid(
    body: &Body,
    line: &Line,
    using: &Uses,
    slot: Slot,
    owner: Slot,
    later: bool,
    parents: &[Option<Slot>],
) -> bool {
    let source = |s: Slot| body.slots[s].sequence_of;
    match &line.step {
        Step::Call { does: Does::Await(_), args, .. }
        | Step::Try { does: Does::Await(_), args, .. } => {
            return later || args.contains(&slot);
        }

        Step::Put { place, .. } if place.root == slot && place.path.is_empty() => return true,
        Step::Name { into, place } if *into == slot => {
            if place.path.is_empty() && source(place.root) != Some(owner) {
                return true;
            }
            return body.slots[slot].name.is_some()
                && body.slots[owner].name.is_none()
                && parents[owner].is_none();
        }
        _ if !later => return false,
        _ => (),
    }

    let mut root = owner;
    for _ in 0..parents.len() {
        if using.fills.iter().any(|(s, _)| *s == root) {
            return true;
        }

        let moves = |(s, how): &(Slot, Want)| {
            *s == root && matches!(how, Want::Use(Use::Change | Use::Take))
        };
        if using.wants.iter().any(moves) {
            return true;
        }
        let Some(parent) = parents[root] else { break };
        root = parent;
    }
    false
}
