//! Which variables get a value while they may have one already, so that Rust wants `mut` for them.

use std::collections::HashSet;

use crate::lower::stepped::flow::lines::{way_out, Frame};
use crate::lower::stepped::flow::seen::block_of;
use crate::lower::stepped::flow::slots::Slots;
use crate::lower::stepped::is_pointer;
use crate::program::{Exit, ExprKind};
use crate::steps::{Body, Does, Line, Make, Slot, Step, Way};

/// The variables that have a value for all that is known, or nothing where no way leads to.
type There = Option<HashSet<Slot>>;

/// The variables of a function that need `mut`.
pub fn repeated(body: &Body, slots: &Slots) -> HashSet<Slot> {
    let given = (0..body.slots.len()).filter(|slot| body.slots[*slot].given.is_some()).collect();
    let mut flow =
        Flow { body, slots, found: HashSet::new(), frames: Vec::new(), came: Vec::new() };
    flow.lines(&body.lines, Some(given));
    flow.found
}

/// The steps on every way through a function.
struct Flow<'a> {
    body: &'a Body,
    slots: &'a Slots,
    found: HashSet<Slot>,
    frames: Vec<Frame<'a>>,
    /// What the ways that lead somewhere else had with them.
    came: Vec<(Way, HashSet<Slot>)>,
}

impl<'a> Flow<'a> {
    /// Goes through a block, and gives what is there at its end.
    fn lines(&mut self, lines: &'a [Line], mut there: There) -> There {
        let block = block_of(lines);

        for (at, line) in lines.iter().enumerate() {
            let mut now = there?;
            self.slots.before(block, at).iter().for_each(|slot| {
                now.remove(slot);
            });
            there = self.step(&line.step, now);
        }
        there
    }

    /// Rust borrows an iterator or a local object directly when no pointer stands for it.
    fn lends(&mut self, does: &Does, args: &[Slot]) {
        let mut mark = |slot| {
            let slot = self.slots.of(slot);
            let kept = &self.body.slots[slot];
            if kept.given.is_none() && !is_pointer(kept) && !kept.is_view {
                self.found.insert(slot);
            }
        };

        match does.itself() {
            Does::Next { .. } => mark(args[0]),
            Does::Crate(call) => {
                for (value, slot) in call.of.iter().chain(&call.args).zip(args) {
                    if matches!(value.kind, ExprKind::Lend(_)) {
                        mark(*slot);
                    }
                }
            }
            _ => {}
        }
    }

    /// Goes through one step.
    fn step(&mut self, step: &'a Step, mut now: HashSet<Slot>) -> There {
        if let Step::Call { does, args, .. } | Step::Try { does, args, .. } = step {
            self.lends(does, args);
        }

        match step {
            Step::Make { into, what } => {
                if let Make::Closure { body, .. } = what {
                    let around = std::mem::take(&mut self.frames);
                    self.lines(body, Some(now.clone()));
                    self.frames = around;
                }
                self.first(*into, &mut now);
            }

            Step::Name { into, place } => {
                let is_same = self.slots.of(*into) == self.slots.of(place.root);
                if !(place.path.is_empty() && is_same) {
                    self.first(*into, &mut now);
                }
            }
            Step::Put { place, .. } if place.path.is_empty() => self.gets(place.root, &mut now),
            Step::Put { .. } => {}
            Step::Call { into, .. } => into.iter().for_each(|into| self.first(*into, &mut now)),

            Step::Leave { to, .. } => {
                self.leaves(*to, now);
                return None;
            }
            Step::Rust(_) => return None,
            _ => return self.ways(step, now),
        }
        Some(now)
    }

    /// Goes through a step of which one way or another is done.
    fn ways(&mut self, step: &'a Step, mut now: HashSet<Slot>) -> There {
        match step {
            Step::Try { into, failed, .. } => {
                let failed = self.lines(failed, Some(now.clone()));
                into.iter().for_each(|into| self.first(*into, &mut now));
                joined(failed, Some(now))
            }

            Step::Choose { yes, no, .. } => {
                let yes = self.lines(yes, Some(now.clone()));
                joined(yes, self.lines(no, Some(now)))
            }
            Step::Open { parts, no, .. } => {
                let no = self.lines(no, Some(now.clone()));
                parts.iter().flatten().for_each(|part| self.first(*part, &mut now));
                joined(no, Some(now))
            }
            _ => self.around(step, now),
        }
    }

    /// Goes through a step that something can leave.
    fn around(&mut self, step: &'a Step, mut now: HashSet<Slot>) -> There {
        match step {
            Step::Loop { way, body } => {
                self.frames.push(Frame::Way(*way));

                // The second round has what the first one left.
                for _ in 0..2 {
                    let end = self.lines(body, Some(now.clone()));
                    let again = self.arrived(Way::Again(*way));
                    now.extend(joined(end, again).into_iter().flatten());
                }
                self.frames.pop();
                self.arrived(Way::Behind(*way))
            }

            Step::Scope { way, body, closes } => {
                self.frames.push(Frame::Way(*way));
                self.frames.push(Frame::Closes(closes));
                let end = self.lines(body, Some(now));
                self.frames.pop();
                let end = self.lines(closes, end);
                self.frames.pop();
                joined(end, self.arrived(Way::Behind(*way)))
            }

            Step::Catch { number, body, handlers } => {
                self.frames.push(Frame::Catch(*number));
                let mut end = self.lines(body, Some(now));
                self.frames.pop();

                let failed = self.arrived(Way::Failed(Exit::Try(*number)));
                for one in handlers {
                    end = joined(end, self.lines(&one.body, failed.clone()));
                }
                end
            }
            _ => Some(now),
        }
    }

    /// Goes away, through what runs on every way out.
    fn leaves(&mut self, to: Way, now: HashSet<Slot>) {
        let mut there = Some(now);

        if !matches!(to, Way::Stop | Way::Never) {
            let around = self.frames.clone();
            for at in (way_out(&around, to)..around.len()).rev() {
                if let Frame::Closes(closes) = around[at] {
                    self.frames.truncate(at);
                    there = self.lines(closes, there);
                }
            }
            self.frames = around;
        }
        self.came.extend(there.map(|there| (to, there)));
    }

    /// What all the ways to a place had with them.
    fn arrived(&mut self, to: Way) -> There {
        let (here, others) =
            std::mem::take(&mut self.came).into_iter().partition(|one| one.0 == to);
        self.came = others;
        let here: Vec<(Way, HashSet<Slot>)> = here;
        here.into_iter().fold(None, |all, (_, one)| joined(all, Some(one)))
    }

    /// Gives a variable its first value, which is a variable of its own each time if it begins there.
    fn first(&mut self, slot: Slot, now: &mut HashSet<Slot>) {
        let slot = self.slots.of(slot);
        match self.slots.begins_here(slot) {
            true => {
                now.insert(slot);
            }
            false => self.gets(slot, now),
        }
    }

    /// Gives a variable a value.
    fn gets(&mut self, slot: Slot, now: &mut HashSet<Slot>) {
        let slot = self.slots.of(slot);
        if !now.insert(slot) {
            self.found.insert(slot);
        }
    }
}

/// What may be there behind either of two ways.
fn joined(one: There, other: There) -> There {
    match (one, other) {
        (Some(one), Some(other)) => Some(one.union(&other).copied().collect()),
        (one, other) => one.or(other),
    }
}
