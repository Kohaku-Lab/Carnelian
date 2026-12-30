//! How long each borrow lasts, what it leads to, and whether that stays as it is for so long.

use crate::homes::choosing::deciding::Deciding;
use crate::homes::choosing::ranges::Range;
use crate::homes::choosing::touches::reaches;
use crate::homes::choosing::uses::From;
use crate::homes::held::{Kind, Layer, Opened};
use crate::homes::reach::is_object;
use crate::steps::Slot;

/// The borrows of a function, by the kinds of now.
pub struct Borrowing {
    /// For each slot, those that it borrows from, and whether it is what is in them.
    leads: Vec<Vec<(Slot, bool)>>,
    /// For each slot that borrows, how long that lasts.
    ranges: Vec<Option<Range>>,
}

impl Borrowing {
    /// The borrows of a function.
    pub fn new(of: &Deciding) -> Self {
        let slots = 0..of.kinds.len();
        let leads: Vec<Vec<(Slot, bool)>> = slots.clone().map(|slot| leads(of, slot)).collect();

        let own =
            slots.clone().map(|slot| if leads[slot].is_empty() { None } else { used(of, slot) });
        let own: Vec<Option<Range>> = own.collect();

        // Whoever borrows from a borrow makes that last as long.
        let mut ranges = own;
        loop {
            let before = ranges.clone();
            for slot in slots.clone() {
                let Some(range) = ranges[slot] else { continue };
                for (other, _) in &leads[slot] {
                    if let Some(longer) = ranges[*other] {
                        ranges[*other] = Some(of.blocks.both(longer, range));
                    }
                }
            }

            if ranges == before {
                break;
            }
        }
        Self { leads, ranges }
    }

    /// The slots that are another name for something that stands by itself, without a pointer.
    pub fn of_own(&self, of: &Deciding) -> Vec<Slot> {
        let leads_to_own = |slot: &Slot| {
            let mut leads = self.leads[*slot].iter();
            leads.any(|(root, is_inside)| !is_inside && of.kinds[*root] == Kind::Own)
        };
        let slots = (0..of.kinds.len()).filter(leads_to_own);
        slots.filter(|slot| of.kinds[*slot] == Kind::View(Layer::Pointer)).collect()
    }

    /// Whether nothing touches what a slot borrows from for as long as it is needed.
    pub fn stays(&self, of: &Deciding, slot: Slot) -> bool {
        let Some(range) = self.ranges[slot] else { return true };
        let alone = matches!(of.kinds[slot], Kind::Change(_));

        self.leads[slot].iter().all(|(root, is_inside)| {
            let gets_another = of.fills[*root].iter().any(|(line, _)| range.has(*line));
            let ty = of.body.slots[*root].ty.bare().clone();
            let is_watched = *is_inside && is_object(&ty);

            let types = [ty];
            let mut effects = of.effects[range.first..range.end].iter();
            let is_touched = is_watched && effects.any(|one| reaches(one, &types, alone, of.reach));
            !gets_another && !is_touched
        })
    }

    /// Whether something borrows from a slot at a line.
    pub fn is_borrowed(&self, slot: Slot, line: usize) -> bool {
        self.leads.iter().zip(&self.ranges).any(|(leads, range)| {
            leads.iter().any(|(root, _)| *root == slot)
                && range.is_some_and(|range| range.has(line))
        })
    }

    /// The things behind pointers that names lead into, each for as long as any of these is needed.
    pub fn opened(&self, of: &Deciding) -> Vec<Opened> {
        let mut all: Vec<(Slot, Range)> = Vec::new();

        for (leads, range) in self.leads.iter().zip(&self.ranges) {
            let Some(range) = range else { continue };
            for (root, _) in leads.iter().filter(|(root, is_inside)| {
                let is_pointer = matches!(
                    of.kinds[*root],
                    Kind::Shared | Kind::Item | Kind::View(Layer::Pointer)
                );
                *is_inside && is_pointer && is_object(&of.body.slots[*root].ty)
            }) {
                join(of, &mut all, *root, *range);
            }
        }

        let mut opened: Vec<Opened> = all
            .into_iter()
            .map(|(slot, range)| Opened { slot, first: range.first, last: range.last })
            .collect();
        opened.sort_by_key(|one| (one.first, one.slot));
        opened
    }
}

/// Adds a range to those of a slot, as one with all that it meets.
fn join(of: &Deciding, all: &mut Vec<(Slot, Range)>, slot: Slot, mut range: Range) {
    while let Some(at) = all.iter().position(|(one, there)| *one == slot && there.meets(&range)) {
        range = of.blocks.both(all.remove(at).1, range);
    }
    all.push((slot, range));
}

/// What a slot borrows from. What is only another name for a borrow leads to the same as that.
fn leads(of: &Deciding, slot: Slot) -> Vec<(Slot, bool)> {
    let is_borrow = |slot: Slot| matches!(of.kinds[slot], Kind::View(_) | Kind::Change(_));
    let mut found = Vec::new();
    let mut open = if is_borrow(slot) { vec![slot] } else { Vec::new() };
    let mut seen = open.clone();

    while let Some(one) = open.pop() {
        for from in of.sources(one) {
            let (roots, is_inside) = match from {
                From::Same(root) => (vec![root], false),
                From::Inside(roots) => (roots, true),
                From::New | From::Anyone => continue,
            };

            for root in roots {
                // A borrow of the data itself, or a second name for a borrow, is that borrow.
                let is_data =
                    matches!(of.kinds[root], Kind::View(Layer::Data) | Kind::Change(Layer::Data));
                let passes = is_borrow(root) && (!is_inside || is_data);

                if passes && of.body.slots[root].given.is_none() {
                    if !seen.contains(&root) {
                        seen.push(root);

                        open.push(root);
                    }
                } else if !found.contains(&(root, is_inside)) {
                    found.push((root, is_inside));
                }
            }
        }
    }
    found
}

/// The lines from where a slot gets its value to the last that uses it.
fn used(of: &Deciding, slot: Slot) -> Option<Range> {
    let uses = of.uses.iter().enumerate();
    let uses = uses.filter(|(_, uses)| uses.wants.iter().any(|(one, _)| *one == slot));
    let fills = of.fills[slot].iter().map(|(line, _)| *line);

    // A round of a loop that needs what the last one left makes it last for the whole loop.
    let loops = of.blocks.loops.iter().copied().filter(|line| of.before[*line][slot]);
    of.blocks.around(uses.map(|(line, _)| line).chain(fills).chain(loops))
}
