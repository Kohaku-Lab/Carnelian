//! The slots that have the same error, and what happens to it.

use crate::contracts::Use;
use crate::homes::choosing::{From, Uses, Want};
use crate::homes::errors::lines::Lines;
use crate::homes::reach::is_error;
use crate::steps::{Body, Does, Kind, Slot, Step, Way};
use crate::types::Type;

/// What happens to one error, by the slots and the lines.
#[derive(Default)]
pub struct Same {
    pub slots: Vec<Slot>,
    /// Where an `except` gets it.
    pub begins: Vec<usize>,
    /// Where it comes out of something that still has it.
    pub copied: Vec<usize>,
    /// Where a slot gets it from another one of these.
    pub named: Vec<(Slot, usize)>,
    pub used: Vec<(Slot, usize)>,
    pub changed: Vec<(Slot, usize)>,
    /// Where something else gets it to keep.
    pub kept: Vec<usize>,
    /// Where it goes on to another `except`.
    pub raised: Vec<usize>,
}

/// The errors of a function.
pub fn errors(body: &Body, lines: &Lines) -> Vec<Same> {
    let holds = |slot: &Slot| {
        let kept = &body.slots[*slot];
        matches!(kept.kind, Kind::Error(_)) || is_error(kept.ty.bare())
    };
    let uses: Vec<Uses> = lines.all.iter().map(|line| Uses::of(body, &line.step)).collect();
    let mut groups: Vec<usize> = (0..body.slots.len()).collect();

    for (slot, want) in uses.iter().flat_map(|one| &one.wants) {
        if let Want::Name(into) = want {
            let (from, to) = (groups[*slot], groups[*into]);
            groups.iter_mut().filter(|group| **group == from).for_each(|group| *group = to);
        }
    }

    // What each of them does, in the order of the lines.
    let mut all: Vec<Same> = Vec::new();
    all.resize_with(body.slots.len(), Same::default);
    for slot in (0..body.slots.len()).filter(holds) {
        all[groups[slot]].slots.push(slot);
    }

    for (at, one) in uses.iter().enumerate() {
        let step = &lines.all[at].step;
        for (slot, want) in one.wants.iter().filter(|(slot, _)| holds(slot)) {
            all[groups[*slot]].note(body, step, (*slot, at), *want);
        }
        for (slot, from) in one.fills.iter().filter(|(slot, _)| holds(slot)) {
            all[groups[*slot]].begin(step, (*slot, at), from);
        }
    }

    all.retain(|one| !one.slots.is_empty());
    all
}

impl Same {
    /// Notes what a line wants from it.
    fn note(&mut self, body: &Body, step: &Step, (slot, at): (Slot, usize), want: Want) {
        self.used.push((slot, at));
        match want {
            Want::Name(_) | Want::Use(Use::Look) => {}
            Want::Use(Use::Change) => self.changed.push((slot, at)),
            _ if goes_on(step) => self.raised.push(at),
            _ if stays(body, step) => self.kept.push(at),
            _ => {}
        }
    }

    /// Notes that a slot has it from a line on.
    fn begin(&mut self, step: &Step, (slot, at): (Slot, usize), from: &From) {
        match (from, step) {
            (From::Same(_), _) => self.named.push((slot, at)),
            (From::New, Step::Catch { .. } | Step::Try { .. }) => self.begins.push(at),
            (From::New, _) => {}
            _ => self.copied.push(at),
        }
    }
}

/// Whether a line raises the error, or makes it the cause of one that is raised.
fn goes_on(step: &Step) -> bool {
    match step {
        Step::Leave { to, .. } => matches!(to, Way::Failed(_) | Way::Stop),
        Step::Call { does, .. } | Step::Try { does, .. } => matches!(does.itself(), Does::Because),
        _ => false,
    }
}

/// Whether something may still have what a line gets, once that is over.
fn stays(body: &Body, step: &Step) -> bool {
    let (into, does) = match step {
        // The caller gets it, and nobody here goes on.
        Step::Leave { .. } => return false,
        Step::Call { into, does, .. } | Step::Try { into, does, .. } => (into, does),
        _ => return true,
    };

    let changes = match does.itself() {
        Does::Function { changes, .. }
        | Does::Method { changes, .. }
        | Does::Static { changes, .. } => changes,
        _ => return true,
    };
    !changes.is_empty() || into.is_some_and(|into| may_have(&body.slots[into].ty))
}

/// Whether a value may have an error in it.
fn may_have(ty: &Type) -> bool {
    match ty {
        Type::Str | Type::Bytes | Type::BigInt | Type::None => false,
        Type::List(one) | Type::Set(one) | Type::Maybe(one) | Type::Own(one) => may_have(one),
        Type::Dict(key, one) => may_have(key) || may_have(one),
        Type::Tuple(parts) => parts.iter().any(may_have),
        ty => !ty.is_plain(),
    }
}
