//! What is true of the variables on every way through a function.

use std::collections::BTreeMap;

use crate::form::plain::variables::begins::{params, Begins};
use crate::form::plain::variables::seen::{fills, uses};
use crate::homes::{backwards, Graph, Held, Home, Homes};
use crate::steps::{Body, Link, Slot, Step};

/// For each slot, whether its variable needs `mut`: it gets a value where it may have one already, or
/// somebody borrows it to change what it has itself.
pub fn changing(
    body: &Body,
    homes: &Homes,
    begins: &Begins,
    cells: &BTreeMap<Slot, bool>,
) -> Vec<bool> {
    let graph = Graph::new(body);
    let count = body.slots.len();
    let mut changing = vec![false; count];

    mark_edits(&graph, homes, &mut changing);
    taken_out(&graph, cells).for_each(|slot| changing[slot] = true);

    // Which variables may have a value before each line.
    let mut there = vec![vec![false; count]; graph.lines.len()];
    let mut open = Vec::new();
    if let Some(first) = there.first_mut() {
        params(body).into_iter().for_each(|slot| first[slot] = true);
        open.push(0);
    }
    let mut came = vec![false; graph.lines.len()];

    while let Some(at) = open.pop() {
        came[at] = true;
        let step = &graph.lines[at].step;

        let mut now = there[at].clone();
        let around = now.clone();

        for (slot, how) in fills(step) {
            changing[slot] |= now[slot] && !begins.begins_with(slot, how);
            now[slot] = true;
        }

        for &to in &graph.next[at] {
            let has = if is_other(step, to) { &around } else { &now };
            let mut is_new = !came[to];
            let back = at >= to && matches!(graph.lines[to].step, Step::Loop { .. });
            let fresh = if back { &[][..] } else { begins.before(to) };

            for (i, (one, has)) in there[to].iter_mut().zip(has).enumerate() {
                if fresh.contains(&i) {
                    continue;
                }
                is_new |= *has && !*one;
                *one |= *has;
            }

            if is_new {
                open.push(to);
            }
        }
    }

    changed_errors(body, &graph, &mut changing);
    changing
}

/// The carrier must also be mutable for a field written through its narrowed name.
fn changed_errors(body: &Body, graph: &Graph, changing: &mut [bool]) {
    for line in &graph.lines {
        let Step::Name { into, place } = &line.step else { continue };
        if matches!(&place.path[..], [Link::Known])
            && body.slots[place.root].ty.error_family().is_some()
        {
            changing[place.root] |= changing[*into];
        }
    }
}

/// Mutable loans except for the implicit publication of a comprehension item.
fn mark_edits(graph: &Graph, homes: &Homes, changing: &mut [bool]) {
    let publications: Vec<_> = graph
        .lines
        .iter()
        .filter_map(|line| match &line.step {
            Step::Batch { work, .. } => work.last().map(|item| item.number),
            _ => None,
        })
        .collect();

    for (at, uses) in homes.held.iter().enumerate() {
        if publications.contains(&at) {
            continue;
        }
        for (slot, held) in uses {
            let has_it = matches!(homes.kinds[*slot], Home::Own | Home::Value);
            changing[*slot] |= *held == Held::BorrowMut && has_it;
        }
    }
}

/// The cells that change after they came out of their list, where they are no borrow any more.
fn taken_out<'a>(
    graph: &'a Graph,
    cells: &'a BTreeMap<Slot, bool>,
) -> impl Iterator<Item = Slot> + 'a {
    graph.lines.iter().filter_map(|line| match &line.step {
        Step::Call { into: Some(slot), .. } if cells.get(slot) == Some(&true) => Some(*slot),
        _ => None,
    })
}

/// Whether a line behind a step is where it goes when nothing comes of it.
fn is_other(step: &Step, to: usize) -> bool {
    match step {
        Step::Try { failed: other, .. } | Step::Open { no: other, .. } => {
            other.first().is_some_and(|line| line.number == to)
        }
        _ => false,
    }
}

/// Unread values by slot, and writes to owned fields that nobody looks at afterwards.
pub fn unread(body: &Body, homes: &Homes) -> (Vec<bool>, bool) {
    let graph = Graph::new(body);
    let at = |line: usize| &graph.lines[line].step;
    let comes_to = |line: usize, holds: &mut Vec<bool>| {
        fills(at(line)).iter().for_each(|(slot, _)| holds[*slot] = false);
        uses(body, at(line)).into_iter().for_each(|slot| holds[slot] = true);
    };
    let behind = backwards(&graph, body.slots.len(), comes_to);

    let mut replaced = false;
    let mut unread = vec![false; body.slots.len()];
    for (line, behind) in behind.iter().enumerate() {
        fills(at(line)).iter().for_each(|(slot, _)| unread[*slot] |= !behind[*slot]);
        if let Step::Put { place, .. } = at(line) {
            replaced |= homes.kinds[place.root] == Home::Own && !behind[place.root];
        }
    }

    let mut first = behind.first().cloned().unwrap_or_else(|| vec![false; body.slots.len()]);
    if !graph.lines.is_empty() {
        comes_to(0, &mut first);
    }
    let given = body.slots.iter().enumerate().filter(|(_, kept)| kept.given.is_some());
    given.for_each(|(slot, _): (Slot, _)| unread[slot] |= !first[slot]);
    (unread, replaced)
}
