//! Which kind each slot is. It begins with what costs least, and goes back to a pointer wherever a line
//! shows that this would not do.

use crate::contracts::{Effects, Use};
use crate::homes::choosing::borrowing::Borrowing;
use crate::homes::choosing::graph::{backwards, Graph};
use crate::homes::choosing::ranges::Blocks;
use crate::homes::choosing::touching::{known, touches, AllEffects};
use crate::homes::choosing::uses::{From, Uses, Want};
use crate::homes::held::{Homes, Kind, Layer};
use crate::homes::lent::guests;
use crate::homes::reach::Reach;
use crate::steps::{Body, Kind as Holds, Line, Make, Shape, Slot, Step};
use crate::types::Type;

/// One function, while its kinds are decided.
pub struct Deciding<'a> {
    pub body: &'a Body,
    pub reach: &'a Reach,
    pub blocks: Blocks,
    /// By the number of the line.
    pub lines: Vec<&'a Line>,
    pub uses: Vec<Uses>,
    pub effects: Vec<Effects>,
    /// For each slot, where it gets a value, and what that is.
    pub fills: Vec<Vec<(usize, From)>>,
    /// Whether any path hands over the data itself.
    pub(super) taken: Vec<bool>,
    /// Whether each slot is used behind each line, and before it.
    pub behind: Vec<Vec<bool>>,
    pub before: Vec<Vec<bool>>,
    /// The slots that a function in this one keeps.
    pub captured: Vec<bool>,
    /// For each line, the slots whose things somebody else may have, too.
    pub known: Vec<Vec<bool>>,
    pub kinds: Vec<Kind>,
    pub guests: Vec<bool>,
    /// The slots for what stands right in an enum, which never changes.
    pub in_enums: Vec<bool>,
    /// The slots that are another name for something without a pointer.
    lent: Vec<Slot>,
}

/// For each slot, whether a function in this one keeps it.
fn captured(body: &Body, lines: &[&Line]) -> Vec<bool> {
    let mut captured = vec![false; body.slots.len()];

    for line in lines {
        if let Step::Make { what: Make::Closure { captures, .. }, .. } = &line.step {
            captures.iter().for_each(|slot| captured[*slot] = true);
        }
    }
    captured
}

/// For each slot, whether it can be what stands right in an enum, or in something there.
fn in_enums(body: &Body, lines: &[&Line]) -> Vec<bool> {
    let mut found = vec![false; body.slots.len()];
    loop {
        let before = found.clone();
        lines.iter().for_each(|line| finds_in_enums(body, &line.step, &mut found));
        if found == before {
            return found;
        }
    }
}

/// Adds what a step takes from there.
fn finds_in_enums(body: &Body, step: &Step, found: &mut [bool]) {
    match step {
        Step::Open { on, shape, parts, .. } => {
            let is_there = matches!(shape, Shape::Variant { .. }) || found[*on];
            let parts = parts.iter().flatten().filter(|slot| body.slots[**slot].is_part);
            parts.for_each(|slot| found[*slot] |= is_there);
        }

        // A variable that had something of its own before can be there from now on.
        Step::Put { place, from } if place.path.is_empty() => found[place.root] |= found[*from],
        Step::Name { into, place } => {
            let is_there = place.path.is_empty() || body.slots[*into].is_part;
            found[*into] |= found[place.root] && is_there;
        }
        _ => {}
    }
}

/// Slots whose data goes to an owner on at least one path.
fn taken(body: &Body, uses: &[Uses]) -> Vec<bool> {
    let mut taken = vec![false; body.slots.len()];
    for &(slot, want) in uses.iter().flat_map(|line| &line.wants) {
        taken[slot] |= want == Want::Use(Use::Take);
    }
    taken
}

impl<'a> Deciding<'a> {
    /// A function in which everything is still what would cost least.
    pub fn new(body: &'a Body, reach: &'a Reach, all: &AllEffects) -> Self {
        let graph = Graph::new(body);
        let lines = &graph.lines;
        let uses: Vec<Uses> =
            lines.iter().map(|line| Uses::within(body, &line.step, reach)).collect();
        let effects = lines.iter().zip(&uses);
        let effects = effects.map(|(line, uses)| touches(body, &line.step, uses, all, reach));

        let mut fills = vec![Vec::new(); body.slots.len()];
        for (at, one) in uses.iter().enumerate() {
            one.fills.iter().for_each(|(slot, from)| fills[*slot].push((at, from.clone())));
        }

        let comes_to = |line: usize, holds: &mut Vec<bool>| {
            uses[line].fills.iter().for_each(|(slot, _)| holds[*slot] = false);
            uses[line].wants.iter().for_each(|(slot, _)| holds[*slot] = true);
        };
        let behind = backwards(&graph, body.slots.len(), comes_to);
        let mut before = behind.clone();
        before.iter_mut().enumerate().for_each(|(line, holds)| comes_to(line, holds));

        let guests = guests(body, &graph.lines);
        let captured = captured(body, &graph.lines);
        let known = known(body, &graph, &uses, (&behind, &captured));
        let effects = effects.collect();
        let blocks = Blocks::new(body);
        let kinds = vec![Kind::Shared; body.slots.len()];

        let mut deciding = Self {
            body,
            reach,
            blocks,
            taken: taken(body, &uses),
            uses,
            effects,

            fills,
            behind,
            before,
            captured,
            known,
            kinds,
            guests,
            in_enums: in_enums(body, &graph.lines),
            lines: graph.lines,
            lent: Vec::new(),
        };

        deciding.kinds = (0..body.slots.len()).map(|slot| deciding.begins(slot)).collect();
        deciding
    }

    /// Decides, and says how each slot goes on wherever it is used.
    pub fn decide(mut self, wants_edits: bool) -> Homes {
        loop {
            let borrowing = self.borrows();
            let slots = 0..self.kinds.len();
            let wrong: Vec<Slot> = slots
                .filter(|slot| self.is_guess(*slot) && !self.holds(*slot, &borrowing))
                .collect();

            if wrong.is_empty() {
                let lines = 0..self.uses.len();
                let held: Vec<_> = lines.map(|line| self.held(line, &borrowing)).collect();
                let quiet = borrowing.quiet(&self, &held);
                let opened = borrowing.opened(&self, &quiet, &held);
                let edits = if wants_edits { borrowing.edits(&self) } else { Vec::new() };

                let (kinds, guests, in_enums) = (self.kinds, self.guests, self.in_enums);
                return Homes { kinds, guests, in_enums, held, opened, quiet, edits };
            }
            wrong.into_iter().for_each(|slot| self.goes_back(slot));
        }
    }

    /// What borrows from what, by the kinds of now. Another name for a thing that stands by itself leads to its
    /// data, and to a pointer once the thing is behind one.
    fn borrows(&mut self) -> Borrowing {
        for slot in std::mem::take(&mut self.lent) {
            if self.kinds[slot] == Kind::View(Layer::Data) {
                self.kinds[slot] = Kind::View(Layer::Pointer);
            }
        }

        // A name is one kind of reference, whatever it stands for.
        for slot in Borrowing::new(self).beside_pointers(self) {
            self.kinds[slot] = Kind::Shared;
        }

        self.lent = Borrowing::new(self).of_own(self);
        for slot in &self.lent {
            self.kinds[*slot] = Kind::View(Layer::Data);
        }
        Borrowing::new(self)
    }

    /// Whether the kind of a slot was a guess, so that it can still be another one.
    pub fn is_guess(&self, slot: Slot) -> bool {
        let kept = &self.body.slots[slot];
        // What stands in something lent is that of somebody else, and how it is had is still open.
        let is_open = kept.is_part || self.guests[slot];
        let is_said = kept.given.is_some() || kept.is_own || kept.is_view && !is_open;

        let is_borrowed_or_own = match self.kinds[slot] {
            Kind::View(_) | Kind::Own => true,
            Kind::Change(_) => is_open,
            _ => false,
        };
        !is_said && kept.kind == Holds::Value && is_borrowed_or_own
    }

    /// Where the values of a slot come from, by the kinds of now.
    pub fn sources(&self, slot: Slot) -> Vec<From> {
        let of = |(line, from): &(usize, From)| match from {
            // Some owns its content, or keeps a handle. It cannot be a reference to the option.
            From::Same(other) if matches!(&self.body.slots[slot].ty, Type::Maybe(ty) if **ty == self.body.slots[*other].ty) => {
                if !self.behind[*line][*other] && self.kinds[*other] == Kind::Own {
                    From::New
                } else {
                    From::Anyone
                }
            }

            From::Same(other) if !self.behind[*line][*other] => match self.kinds[*other] {
                Kind::View(_) | Kind::Change(_) => from.clone(),
                Kind::Own | Kind::Value => From::New,
                Kind::Shared | Kind::Item => From::Anyone,
            },
            _ => from.clone(),
        };
        self.fills[slot].iter().map(of).collect()
    }

    /// Whether a guess does for every line that uses the slot, and for all that runs meanwhile.
    fn holds(&self, slot: Slot, borrowing: &Borrowing) -> bool {
        let sources = self.sources(slot);
        let fits = match self.kinds[slot] {
            // It is the very borrow that the function got.
            Kind::Change(_) if self.guests[slot] => borrowing.stays(self, slot),
            Kind::Own => sources.iter().all(|from| *from == From::New),
            _ => {
                let is_borrowed = |from: &From| matches!(from, From::Inside(_) | From::Same(_));
                sources.iter().all(is_borrowed) && borrowing.stays(self, slot)
            }
        };

        let mut lines = self.uses.iter().enumerate();
        fits && lines.all(|(line, uses)| {
            let mut wants = uses.wants.iter().enumerate().filter(|(_, (used, _))| *used == slot);
            wants.all(|(at, (_, want))| self.how(line, at, slot, *want, borrowing).is_some())
        })
    }
}
