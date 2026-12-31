//! Where the steps name each slot, and in which blocks.

use crate::steps::{Body, Does, Line, Make, Slot, Step};

/// What happens to a slot at a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// It gets its value.
    First,
    /// It gets another one.
    Again,
    Used,
}

/// One time that a slot is named.
#[derive(Clone, Debug)]
pub struct Seen {
    pub how: How,
    /// The blocks around it from the outside in, each by its first line, with the line in it that leads here.
    pub path: Vec<(usize, usize)>,
}

impl Seen {
    /// Whether a value that comes here is there at `other`: further on in the same block, or below that.
    pub fn covers(&self, other: &Seen) -> bool {
        let Some(((block, line), around)) = self.path.split_last() else { return false };
        let Some((same, _)) = other.path.split_at_checked(around.len()) else { return false };
        let there = other.path.get(around.len());
        same == around && there.is_some_and(|(at, from)| at == block && from >= line)
    }
}

/// Gives every time that a slot is named in these lines.
pub fn look(
    body: &Body,
    lines: &[Line],
    path: &mut Vec<(usize, usize)>,
    found: &mut dyn FnMut(Slot, Seen),
) {
    let Some(block) = lines.first().map(|line| line.number) else { return };

    for line in lines {
        path.push((block, line.number));
        let calls = match &line.step {
            Step::Together(jobs) if !line.step.waits() => jobs.as_slice(),
            _ => std::slice::from_ref(line),
        };

        for one in calls {
            for slot in uses(body, &one.step) {
                found(slot, Seen { how: How::Used, path: path.clone() });
            }
            for (slot, how) in fills(&one.step) {
                found(slot, Seen { how, path: path.clone() });
            }
            one.step.below().into_iter().for_each(|below| look(body, below, path, found));
        }
        path.pop();
    }
}

/// The slots that get a value at a step.
pub fn fills(step: &Step) -> Vec<(Slot, How)> {
    let first = |slot: &Slot| (*slot, How::First);
    match step {
        Step::Make { into, .. } | Step::Name { into, .. } => vec![(*into, How::First)],
        Step::Put { place, .. } if place.path.is_empty() => vec![(place.root, How::Again)],

        Step::Batch { into, params, .. } => params.iter().chain([into]).map(first).collect(),
        Step::Call { into, .. } => into.iter().map(first).collect(),
        Step::Try { into, error, .. } => into.iter().chain([error]).map(first).collect(),
        Step::Open { parts, .. } => parts.iter().flatten().map(first).collect(),
        Step::Catch { handlers, .. } => handlers.iter().map(|one| first(&one.into)).collect(),
        _ => Vec::new(),
    }
}

/// The slots that a step looks at itself: all that it names, without one time for each that it fills.
pub fn uses(body: &Body, step: &Step) -> Vec<Slot> {
    match step {
        // What a function keeps is looked at by its lines.
        Step::Make { what: Make::Closure { .. }, .. } => return Vec::new(),
        Step::Call { does: Does::LetGo, .. } => return Vec::new(),
        Step::Rust(lines) => {
            let says = |name: &String| lines.iter().any(|line| line.text.contains(name));
            let slots = body.slots.iter().enumerate();
            let said = slots.filter(|(_, kept)| kept.name.as_ref().is_some_and(says));
            return said.map(|(slot, _)| slot).collect();
        }
        _ => {}
    }

    let mut all = step.slots();
    for (slot, _) in fills(step) {
        if let Some(at) = all.iter().position(|one| *one == slot) {
            all.remove(at);
        }
    }
    all
}
