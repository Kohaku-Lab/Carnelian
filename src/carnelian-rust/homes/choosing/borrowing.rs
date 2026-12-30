//! How long each borrow lasts, what it leads to, and whether that stays as it is for so long.

use crate::contracts::Use;
use crate::homes::choosing::deciding::Deciding;
use crate::homes::choosing::ranges::Range;
use crate::homes::choosing::touches::{reaches, with_slots};
use crate::homes::choosing::uses::{From, Uses, Want};
use crate::homes::held::{Held, Kind, Layer, Opened};
use crate::homes::reach::{is_behind, is_object};
use crate::steps::{Line, Slot, Step};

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
        self.ranges[slot].is_none_or(|range| self.keeps(of, slot, range))
    }

    /// The same for these lines.
    fn keeps(&self, of: &Deciding, slot: Slot, range: Range) -> bool {
        let alone = matches!(of.kinds[slot], Kind::Change(_));

        self.leads[slot].iter().all(|(root, is_inside)| {
            let gets_another = of.fills[*root].iter().any(|(line, _)| range.has(*line));
            // A reference to the data itself is to all that can change of it.
            let is_data = of.kinds[slot] == Kind::View(Layer::Data);
            let is_watched = (*is_inside || is_data) && is_object(&of.body.slots[*root].ty);
            let is_let_go = of.kinds[*root] == Kind::Item
                && of.blocks.lets_go.iter().any(|(line, one)| one == root && range.has(*line));
            !gets_another && !is_let_go && !(is_watched && touched(of, *root, range, alone))
        })
    }

    /// For each loop, the slots in it whose things stay as they are until it is over.
    pub fn quiet(&self, of: &Deciding, held: &[Vec<(Slot, Held)>]) -> Vec<(usize, Slot)> {
        let mut all = Vec::new();
        for line in &of.blocks.loops {
            let Some(range) = of.blocks.around([*line]) else { continue };
            // What a loop goes through may only be named in the lines right before it.
            let around = range.first.saturating_sub(3)..range.end;
            let wants = of.uses[around].iter().flat_map(|uses| &uses.wants);
            let mut slots: Vec<Slot> = wants.map(|(slot, _)| *slot).collect();
            slots.sort_unstable();
            slots.dedup();

            let stays = |slot: &Slot| {
                if of.kinds[*slot] == Kind::Item {
                    return super::uses::alone(of, *slot, range);
                }

                let gets_another = of.fills[*slot].iter().any(|(line, _)| range.has(*line));
                let goes = |(one, held): &(Slot, Held)| {
                    one == slot && matches!(held, Held::Move | Held::TakeOut)
                };
                let goes_away = held[range.first..range.end].iter().flatten().any(goes);
                let is_object = is_object(&of.body.slots[*slot].ty);
                let is_touched = is_object && touched(of, *slot, range, false);
                !gets_another && !goes_away && !is_touched && self.keeps(of, *slot, range)
            };

            all.extend(slots.into_iter().filter(stays).map(|slot| (*line, slot)));
        }
        all
    }

    /// Whether something borrows from a slot at a line.
    pub fn is_borrowed(&self, slot: Slot, line: usize) -> bool {
        self.leads.iter().zip(&self.ranges).any(|(leads, range)| {
            leads.iter().any(|(root, _)| *root == slot)
                && range.is_some_and(|range| range.has(line))
        })
    }

    /// The last look before each write where one exclusive borrow could cover both.
    pub fn edits(&self, of: &Deciding) -> Vec<Option<usize>> {
        let mut edits = vec![None; of.uses.len()];
        let mut loans = vec![Vec::new(); of.kinds.len()];
        for (leads, range) in self.leads.iter().zip(&self.ranges) {
            let Some(range) = range else { continue };
            for &(root, _) in leads {
                loans[root].push(*range);
            }
        }
        Self::edits_in(of, &of.body.lines, &loans, &mut edits);
        edits
    }

    /// A borrow cannot cross a branch, another loan or a call that could reach the same place.
    fn edits_in(of: &Deciding, lines: &[Line], loans: &[Vec<Range>], edits: &mut [Option<usize>]) {
        let mut last = std::collections::HashMap::new();
        for line in lines {
            let end = line.number;

            if let Step::Put { place, .. } = &line.step {
                let root = place.root;
                if let Some(first) = last.get(&root).copied() {
                    let range = Range { first: first + 1, last: end - 1, end };

                    // A borrow from the read through the operation is the old value itself.
                    let free = loans[root].iter().all(|loan| {
                        loan.end <= first
                            || loan.first > end
                            || (loan.first == first && loan.end == end)
                    });
                    if free && !touched(of, root, range, true) {
                        edits[end] = Some(first);
                    }
                }
            }

            let below = line.step.below();
            if !below.is_empty() {
                last.clear();
                for block in below {
                    Self::edits_in(of, block, loans, edits);
                }
            } else {
                for &(slot, _) in &of.uses[end].wants {
                    last.insert(slot, end);
                }
            }
        }
    }

    /// The things behind pointers that names lead into, each for as long as any of these is needed. What is
    /// `quiet` in a loop is opened once for all of its rounds.
    pub fn opened(&self, of: &Deciding, quiet: &[(usize, Slot)]) -> Vec<Opened> {
        let mut all: Vec<(Slot, Range)> = Vec::new();

        for (leads, range) in self.leads.iter().zip(&self.ranges) {
            let Some(range) = range else { continue };
            for (root, _) in leads.iter().filter(|(root, is_inside)| {
                let is_pointer = matches!(
                    of.kinds[*root],
                    Kind::Shared | Kind::Item | Kind::View(Layer::Pointer)
                );
                *is_inside && is_pointer && is_behind(&of.body.slots[*root].ty)
            }) {
                join(of, &mut all, *root, widest(of, quiet, *root, *range));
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

/// Whether these lines may change what a slot leads to, or look at it if somebody has to be `alone` with it.
fn touched(of: &Deciding, slot: Slot, range: Range, alone: bool) -> bool {
    match of.kinds[slot] {
        // Rust lets nobody change it for as long as it is lent.
        Kind::View(Layer::Data) => false,

        // Nobody else knows of it, so that only its own name leads there.
        Kind::Own | Kind::Change(Layer::Data) => {
            let mut lines = of.uses[range.first..range.end].iter();
            let is_look = |want: &Want| match want {
                Want::Use(one) => *one == Use::Look,
                Want::Name(into) => matches!(of.kinds[*into], Kind::View(_)),
                Want::Pointer => false,
            };

            let changes = |uses: &Uses| {
                let mut wants = uses.wants.iter().filter(|(one, _)| *one == slot);
                wants.any(|(_, want)| alone || !is_look(want))
            };
            lines.any(changes) || of.blocks.rust.iter().any(|line| range.has(*line))
        }

        _ => {
            let types = [of.body.slots[slot].ty.bare().clone()];
            let mut lines = range.first..range.end;
            lines.any(|line| {
                // What changes something that nobody else knows of is not seen here.
                let is_known = |slot: Slot| of.kinds[slot] != Kind::Own;
                let direct = with_slots(of.body, &of.uses[line], is_known);
                reaches(&of.effects[line], &types, alone, of.reach)
                    || reaches(&direct, &types, alone, of.reach)
            })
        }
    }
}

/// The outermost loop around a range in which a slot is `quiet`, or the range where there is none. An item is
/// not the whole of what it is in, and stays with the lines that need it.
fn widest(of: &Deciding, quiet: &[(usize, Slot)], slot: Slot, range: Range) -> Range {
    if of.kinds[slot] == Kind::Item {
        return range;
    }

    let loops = quiet.iter().filter(|(_, one)| *one == slot);
    let mut around = loops.filter_map(|(line, _)| of.blocks.around([*line]));
    around.find(|one| one.first < range.first && range.end <= one.end).unwrap_or(range)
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
