//! How long each borrow lasts, what it leads to, and whether that stays as it is for so long.

use crate::contracts::Use;
use crate::homes::choosing::deciding::Deciding;
use crate::homes::choosing::ranges::{used, widest, Range};
use crate::homes::choosing::touching::{reaches, with_slots};
use crate::homes::choosing::uses::{From, Uses, Want};
use crate::homes::held::{Held, Kind, Layer, Opened};
use crate::homes::reach::{is_behind, is_object};
use crate::steps::Slot;
use crate::types::{is_of_project, Type};

/// The borrows of a function, by the kinds of now.
pub struct Borrowing {
    /// For each slot, those that it borrows from, and whether it is what is in them.
    pub(super) leads: Vec<Vec<(Slot, bool)>>,
    /// For each slot that borrows, how long that lasts.
    pub(super) ranges: Vec<Option<Range>>,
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
            leads.any(|(root, is_inside)| {
                let ty = &of.body.slots[*root].ty;
                let data = matches!(ty, Type::Rust(one) if one.stored.is_empty())
                    || matches!(ty, Type::Class(n, _) if is_of_project(n));
                *is_inside && data || !is_inside && of.kinds[*root] == Kind::Own
            })
        };

        let slots = (0..of.kinds.len()).filter(leads_to_own);
        slots.filter(|slot| of.kinds[*slot] == Kind::View(Layer::Pointer)).collect()
    }

    /// The things that stand by themselves, where a name for one may be a pointer in something else as well.
    pub fn beside_pointers(&self, of: &Deciding) -> Vec<Slot> {
        let names = (0..of.kinds.len()).filter(|slot| {
            let kept = &of.body.slots[*slot];
            matches!(of.kinds[*slot], Kind::View(_)) && !kept.is_part && is_object(&kept.ty)
        });

        let roots = names.flat_map(|slot| {
            let is_own = |(root, is_inside): &&(Slot, bool)| {
                !is_inside && of.kinds[*root] == Kind::Own && of.is_guess(*root)
            };
            let own: Vec<Slot> = self.leads[slot].iter().filter(is_own).map(|one| one.0).collect();
            let is_mixed = self.leads[slot].iter().any(|(root, is_inside)| {
                *is_inside || matches!(of.kinds[*root], Kind::Shared | Kind::View(Layer::Pointer))
            });

            if is_mixed {
                own
            } else {
                Vec::new()
            }
        });
        roots.collect()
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
            let is_data = matches!(of.kinds[slot], Kind::View(Layer::Data) | Kind::Change(_));
            let is_watched = (*is_inside || is_data) && is_object(&of.body.slots[*root].ty);
            let is_let_go = of.kinds[*root] == Kind::Item
                && of.blocks.lets_go.iter().any(|(line, one)| one == root && range.has(*line));

            // Whoever changes a part has to have the whole alone, and not behind a pointer.
            let is_open = alone
                && *is_inside
                && of.body.slots[slot].is_part
                && !matches!(of.kinds[*root], Kind::Own | Kind::Change(Layer::Data));
            let is_touched = is_watched && touched(of, *root, range, alone.then_some(slot));
            !gets_another && !is_let_go && !is_open && !is_touched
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
                let is_touched = is_object && touched(of, *slot, range, None);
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

                let ty = &of.body.slots[*root].ty;
                // A name for a place leads to what may be nothing, too.
                let is_maybe = of.kinds[*root] == Kind::Item && matches!(ty, Type::Maybe(_));
                *is_inside && is_pointer && (is_behind(ty) || is_maybe)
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

/// Whether these lines may change what a slot leads to, or look at it if somebody has to be `alone` with it. The
/// line that gives him his name for it is none of them.
pub(super) fn touched(of: &Deciding, slot: Slot, range: Range, alone: Option<Slot>) -> bool {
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
                let gives_name =
                    alone.is_some_and(|who| uses.fills.iter().any(|(one, _)| *one == who));
                let mut wants = uses.wants.iter().filter(|(one, _)| *one == slot);

                // A name that can change a part needs the whole thing alone as well.
                let is_open = uses.fills.iter().any(|(into, from)| {
                    matches!(of.kinds[*into], Kind::Change(_))
                        && matches!(from, From::Inside(roots) if roots.contains(&slot))
                });
                !gives_name && (is_open || wants.any(|(_, want)| alone.is_some() || !is_look(want)))
            };
            lines.any(changes) || of.blocks.rust.iter().any(|line| range.has(*line))
        }

        _ => {
            let types = [of.body.slots[slot].ty.bare().clone()];
            let mut lines = range.first..range.end;

            lines.any(|line| {
                // What changes something that nobody else knows of is not seen here.
                let is_known =
                    |one: Slot| one == slot || of.kinds[one] != Kind::Own && of.known[line][one];
                let direct = with_slots(of.body, &of.uses[line], is_known);
                reaches(&of.effects[line], &types, alone.is_some(), of.reach)
                    || reaches(&direct, &types, alone.is_some(), of.reach)
            })
        }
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
    let is_alone = matches!(of.kinds[slot], Kind::Change(_)) && of.is_guess(slot);
    // The handle of a walk over an iterator.
    let kept = &of.body.slots[slot];
    let carries = kept.ty.foreign().is_some_and(|one| one.borrows)
        || kept.kind == crate::steps::Kind::Walk && !matches!(kept.ty, Type::Iterator(_));
    let mut open = if is_borrow(slot) || carries { vec![slot] } else { Vec::new() };
    let mut seen = open.clone();

    while let Some(one) = open.pop() {
        let sources = if carries {
            of.fills[one].iter().map(|(_, from)| from.clone()).collect()
        } else {
            of.sources(one)
        };
        for from in sources {
            let (roots, is_inside) = match from {
                From::Same(root) => (vec![root], false),
                From::Inside(roots) | From::Holding(roots) => (roots, true),
                From::New | From::Anyone => continue,
            };

            for root in roots {
                let own_option =
                    of.kinds[root] == Kind::Own && matches!(of.body.slots[root].ty, Type::Maybe(_));
                let is_inside = is_inside && !own_option;
                // A borrow of the data itself, or a second name for a borrow, is that borrow.
                let is_data =
                    matches!(of.kinds[root], Kind::View(Layer::Data) | Kind::Change(Layer::Data));
                let carrier = of.transfers_borrow(one, root);
                let passes = carries && (!is_inside || carrier)
                    || is_borrow(root) && (!is_inside || is_data);

                // Whoever changes it has every name on the way there alone. A name on the way that can
                // change it does not do so meanwhile.
                let is_open = is_alone || matches!(of.kinds[root], Kind::Change(_));
                let follows = passes && of.body.slots[root].given.is_none();
                if (!follows || is_open) && !found.contains(&(root, is_inside)) {
                    found.push((root, is_inside));
                }

                if follows && !seen.contains(&root) {
                    seen.push(root);
                    open.push(root);
                }
            }
        }
    }
    found
}
