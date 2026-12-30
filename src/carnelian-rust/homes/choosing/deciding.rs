//! Which kind each slot is. It begins with what costs least, and goes back to a pointer wherever a line
//! shows that this would not do.

use crate::contracts::Effects;
use crate::homes::choosing::borrowing::{self, Borrowing};
use crate::homes::choosing::graph::{backwards, Graph};
use crate::homes::choosing::ranges::Blocks;
use crate::homes::choosing::touches::{touches, AllEffects};
use crate::homes::choosing::uses::{From, Uses, Want};
use crate::homes::held::{Held, Homes, Kind, Layer};
use crate::homes::reach::{is_object, Reach};
use crate::program::Mode;
use crate::steps::{Body, Kind as Holds, Make, Slot, Step};

/// One function, while its kinds are decided.
pub struct Deciding<'a> {
    pub body: &'a Body,
    pub reach: &'a Reach,
    pub blocks: Blocks,
    /// By the number of the line.
    pub uses: Vec<Uses>,
    pub effects: Vec<Effects>,
    /// For each slot, where it gets a value, and what that is.
    pub fills: Vec<Vec<(usize, From)>>,
    /// Whether each slot is used behind each line, and before it.
    behind: Vec<Vec<bool>>,
    pub before: Vec<Vec<bool>>,
    /// The slots that a function in this one keeps.
    captured: Vec<bool>,
    pub kinds: Vec<Kind>,
}

impl<'a> Deciding<'a> {
    /// A function in which everything is still what would cost least.
    pub fn new(body: &'a Body, reach: &'a Reach, all: &AllEffects) -> Self {
        let graph = Graph::new(body);
        let lines = &graph.lines;
        let uses: Vec<Uses> = lines.iter().map(|line| Uses::of(body, &line.step)).collect();
        let effects = lines.iter().zip(&uses);
        let effects = effects.map(|(line, uses)| touches(body, &line.step, uses, all, reach));

        let mut fills = vec![Vec::new(); body.slots.len()];
        for (at, one) in uses.iter().enumerate() {
            one.fills.iter().for_each(|(slot, from)| fills[*slot].push((at, from.clone())));
        }

        let mut captured = vec![false; body.slots.len()];
        for line in lines {
            if let Step::Make { what: Make::Closure { captures, .. }, .. } = &line.step {
                captures.iter().for_each(|slot| captured[*slot] = true);
            }
        }

        let comes_to = |line: usize, holds: &mut Vec<bool>| {
            uses[line].fills.iter().for_each(|(slot, _)| holds[*slot] = false);
            uses[line].wants.iter().for_each(|(slot, _)| holds[*slot] = true);
        };
        let behind = backwards(&graph, body.slots.len(), comes_to);
        let mut before = behind.clone();
        before.iter_mut().enumerate().for_each(|(line, holds)| comes_to(line, holds));

        let effects = effects.collect();
        let blocks = Blocks::new(body);
        let kinds = vec![Kind::Shared; body.slots.len()];

        let mut deciding =
            Self { body, reach, blocks, uses, effects, fills, behind, before, captured, kinds };

        deciding.kinds = (0..body.slots.len()).map(|slot| deciding.begins(slot)).collect();
        deciding
    }

    /// Decides, and says how each slot goes on wherever it is used.
    pub fn decide(mut self) -> Homes {
        loop {
            let borrowing = Borrowing::new(&self);
            for slot in borrowing.of_own(&self) {
                self.kinds[slot] = Kind::View(Layer::Data);
            }
            let slots = 0..self.kinds.len();
            let wrong: Vec<Slot> = slots
                .filter(|slot| self.is_guess(*slot) && !self.holds(*slot, &borrowing))
                .collect();

            if wrong.is_empty() {
                let lines = 0..self.uses.len();
                let held: Vec<_> = lines.map(|line| self.held(line, &borrowing)).collect();
                let opened = borrowing.opened(&self);
                let quiet = borrowing::quiet(&self, &held);
                return Homes { kinds: self.kinds, held, opened, quiet };
            }
            wrong.into_iter().for_each(|slot| self.goes_back(slot));
        }
    }

    /// What a slot is by the words of the program, or what would cost least where there are none.
    fn begins(&self, slot: Slot) -> Kind {
        let kept = &self.body.slots[slot];
        let is_object = is_object(&kept.ty);

        match kept.given {
            Some(mode) if kept.is_view => match mode {
                Mode::Mutable => Kind::Change(Layer::Data),
                _ => Kind::View(Layer::Data),
            },
            Some(_) if kept.is_own => Kind::Own,
            Some(_) if is_object => Kind::View(Layer::Pointer),
            Some(_) if kept.ty.is_plain() => Kind::Value,
            Some(_) => Kind::View(Layer::Data),
            None => self.guess(slot, is_object),
        }
    }

    /// What costs least for a slot that nothing is said about.
    fn guess(&self, slot: Slot, is_object: bool) -> Kind {
        let kept = &self.body.slots[slot];
        let plain = if is_object { Kind::Shared } else { Kind::Value };
        if kept.kind != Holds::Value || kept.is_own {
            return Kind::Own;
        }

        if kept.is_lent {
            return Kind::Item;
        }
        if kept.ty.is_plain() || self.captured[slot] {
            return plain;
        }

        let mut all = Vec::new();
        self.roughly(slot, &mut vec![slot], &mut all);
        if !all.is_empty() && all.iter().all(|from| matches!(from, From::Inside(_) | From::Same(_)))
        {
            let is_data = kept.is_part || kept.is_view || !is_object;
            return Kind::View(if is_data { Layer::Data } else { Layer::Pointer });
        }

        let is_new = !all.is_empty() && all.iter().all(|from| *from == From::New);
        if is_new && is_object {
            Kind::Own
        } else {
            plain
        }
    }

    /// Where the values of a slot come from, through all that only pass them on.
    fn roughly(&self, slot: Slot, seen: &mut Vec<Slot>, all: &mut Vec<From>) {
        for (line, from) in &self.fills[slot] {
            match from {
                From::Same(other) if seen.contains(other) => {}

                From::Same(other) if !self.behind[*line][*other] => {
                    seen.push(*other);
                    match self.body.slots[*other].given {
                        Some(_) => all.push(from.clone()),
                        None => self.roughly(*other, seen, all),
                    }
                }
                _ => all.push(from.clone()),
            }
        }
    }

    /// Whether the kind of a slot was a guess, so that it can still be another one.
    fn is_guess(&self, slot: Slot) -> bool {
        let kept = &self.body.slots[slot];
        let is_said = kept.given.is_some() || kept.is_own || kept.is_view;
        !is_said
            && kept.kind == Holds::Value
            && matches!(self.kinds[slot], Kind::View(_) | Kind::Change(_) | Kind::Own)
    }

    /// Lets a slot be a pointer, or a value of its own. What it only was another name for, too.
    fn goes_back(&mut self, slot: Slot) {
        let is_object = is_object(&self.body.slots[slot].ty);
        self.kinds[slot] = match (self.body.slots[slot].is_part, is_object) {
            (true, _) => Kind::Item,
            (false, true) => Kind::Shared,
            (false, false) => Kind::Value,
        };
        if self.kinds[slot] == Kind::Item {
            self.keeps_names(slot);
        }

        for (_, from) in &self.fills[slot] {
            if let From::Same(other) = from {
                let kept = &self.body.slots[*other];
                let is_said = kept.is_own || kept.given.is_some();
                if self.kinds[*other] == Kind::Own && !is_said && is_object {
                    self.kinds[*other] = Kind::Shared;
                }
            }
        }
    }

    /// A thing that knows of the names for its parts is behind a pointer, and a name for one is the same
    /// under each other name.
    fn keeps_names(&mut self, slot: Slot) {
        let from = self.fills[slot].iter().flat_map(|(_, from)| match from {
            From::Inside(roots) => roots.clone(),
            From::Same(other) => vec![*other],
            _ => Vec::new(),
        });
        let to = (0..self.kinds.len())
            .filter(|other| self.fills[*other].iter().any(|(_, from)| *from == From::Same(slot)));

        for other in from.chain(to).collect::<Vec<_>>() {
            let kept = &self.body.slots[other];
            if kept.is_part && matches!(self.kinds[other], Kind::View(_)) && self.is_guess(other) {
                self.kinds[other] = Kind::Item;
                self.keeps_names(other);
            } else if self.kinds[other] == Kind::Own && self.is_guess(other) {
                self.kinds[other] = Kind::Shared;
            }
        }
    }

    /// Where the values of a slot come from, by the kinds of now.
    pub fn sources(&self, slot: Slot) -> Vec<From> {
        let of = |(line, from): &(usize, From)| match from {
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

    /// Whether nothing uses a slot after the argument at `at` of a line, and nothing borrows from it.
    fn is_last(&self, line: usize, at: usize, slot: Slot, borrowing: &Borrowing) -> bool {
        let wants = &self.uses[line].wants;
        !self.behind[line][slot]
            && wants[at + 1..].iter().all(|(other, _)| *other != slot)
            && !borrowing.is_borrowed(slot, line)
    }

    /// How a slot goes to the argument at `at` of a line, or `None` where its kind does not do.
    fn how(
        &self,
        line: usize,
        at: usize,
        slot: Slot,
        want: Want,
        borrowing: &Borrowing,
    ) -> Option<Held> {
        let kind = self.kinds[slot];
        let is_last = self.is_last(line, at, slot, borrowing);
        let is_fixed = !is_object(&self.body.slots[slot].ty);

        match want {
            Want::Pointer if is_fixed => Some(Held::Borrow),
            Want::Pointer => match kind {
                Kind::Own | Kind::View(Layer::Data) | Kind::Change(Layer::Data) => None,
                _ => Some(Held::Lend),
            },
            Want::Use(wants) => kind.held(wants, is_last, is_fixed),
            Want::Name(into) => kind.named(self.kinds[into], is_last),
        }
    }

    /// How each slot goes on at a line. A word that does not hold was refused before.
    fn held(&self, line: usize, borrowing: &Borrowing) -> Vec<(Slot, Held)> {
        let wants = self.uses[line].wants.iter().enumerate();
        let how = |(at, (slot, want)): (usize, &(Slot, Want))| {
            (*slot, self.how(line, at, *slot, *want, borrowing).unwrap_or(Held::Lend))
        };
        wants.map(how).collect()
    }
}
