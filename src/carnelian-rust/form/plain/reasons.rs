//! Why something has to be copied: who keeps it, and who needs it again.

use crate::form::plain::Plain;
use crate::form::rust::Why;
use crate::homes::{From, Home, Uses};
use crate::source::Span;
use crate::steps::{Does, Line, Link, Make, Slot, Step};
use crate::types::Type;

/// Where something stands that a slot is a name for.
enum Origin {
    /// The very thing in this slot.
    Same(Slot),
    /// A part of what is in this slot.
    Part(Slot),
    /// An item of what a loop goes through.
    Item(Slot),
    /// A piece of the text in this slot.
    Piece(Slot),
}

impl Plain<'_> {
    /// Why nobody can have what is in a slot, but only a copy.
    pub(super) fn why(&self, slot: Slot) -> Why {
        let kept = &self.body.slots[slot];
        let name = kept.name.clone().unwrap_or_default();
        if kept.given.is_some() {
            return Why::Lent(
                name,
                (kept.ty.can_be_own() && !kept.is_own).then(|| kept.ty.clone()),
            );
        }

        if self.is_constant(slot) {
            return Why::Constant;
        }
        if matches!(self.homes.kinds[slot], Home::View(_) | Home::Change(_)) {
            return self.why_part(slot);
        }
        if name.is_empty() {
            return Why::Kept;
        }
        match needed(&self.body.lines, slot, self.number) {
            Some(span) => Why::NeededAt(name, span),
            None if self.turns > 0 => Why::NeededAgain(name),
            None => Why::Kept,
        }
    }

    /// Why what a slot names stays where it is.
    pub(super) fn why_part(&self, slot: Slot) -> Why {
        let mut here = slot;
        let mut is_item = false;

        // A name of the program says more than a slot that only the steps know.
        for _ in 0..self.body.slots.len() {
            let found = origin(self, &self.body.lines, here);
            let Some(origin) = found.filter(|_| !self.body.slots[here].changes) else { break };
            let (of, is_piece) = match origin {
                Origin::Same(of) if of == slot => break,
                Origin::Same(of) => return self.why(of),
                Origin::Part(of) => (of, false),
                Origin::Item(of) => {
                    is_item = true;
                    (of, false)
                }
                Origin::Piece(of) => (of, true),
            };

            let name = self.body.slots[of].name.clone();
            match name {
                Some(name) if is_piece => return Why::Slice(Some(name)),
                Some(name) if is_item => return Why::ItemOf(Some(name)),
                Some(name) => return Why::PartOf(name),
                None if of == here => break,
                None => here = of,
            }
        }

        if is_item {
            return Why::ItemOf(None);
        }
        Why::Kept
    }

    /// Whether a slot is a name for a constant at the top of the file.
    fn is_constant(&self, slot: Slot) -> bool {
        let is_made = |line: &Line| {
            let Step::Make { into, what: Make::Const { .. } } = &line.step else { return None };
            (*into == slot).then_some(())
        };
        first(&self.body.lines, &is_made).is_some()
    }

    /// Whether what a slot has is written in the program, whichever way the lines go. To have that as a text is
    /// no copy of anything.
    pub(super) fn is_written_there(&self, slot: Slot) -> bool {
        let mut all = Vec::new();
        self.fillings(&self.body.lines, slot, &mut all);
        !all.is_empty()
            && all
                .into_iter()
                .all(|of| of.is_some_and(|of| of == slot || self.is_written_there(of)))
    }

    /// What each line fills a slot with: itself for something written there, or the slot that has it.
    fn fillings(&self, lines: &[Line], slot: Slot, all: &mut Vec<Option<Slot>>) {
        for line in lines {
            match &line.step {
                Step::Make { into, what } if *into == slot => {
                    let is_text = matches!(what, Make::Text(_) | Make::Written(_) | Make::Bytes(_));
                    all.push(is_text.then_some(slot));
                }

                step => {
                    let fills = Uses::of(self.body, step).fills.into_iter();
                    all.extend(fills.filter(|(into, _)| *into == slot).map(
                        |(_, from)| match from {
                            From::Same(of) if of != slot => Some(of),
                            _ => None,
                        },
                    ));
                }
            }

            line.step.below().into_iter().for_each(|lines| self.fillings(lines, slot, all));
        }
    }

    /// The part of the program that a slot has its value from.
    pub(super) fn made_at(&self, slot: Slot) -> Option<Span> {
        first(&self.body.lines, &|line| {
            let fills = Uses::of(self.body, &line.step).fills;
            fills.iter().any(|(into, _)| *into == slot).then_some(line.span)
        })
    }
}

/// The first answer of these lines and those below them.
fn first<T>(lines: &[Line], ask: &impl Fn(&Line) -> Option<T>) -> Option<T> {
    lines.iter().find_map(|line| {
        let below = || line.step.below().into_iter().find_map(|lines| first(lines, ask));
        ask(line).or_else(below)
    })
}

/// Where the thing stands that a slot gets from a line, or from one below it.
fn origin(plain: &Plain<'_>, lines: &[Line], slot: Slot) -> Option<Origin> {
    lines.iter().find_map(|line| {
        let below = line.step.below().into_iter().find_map(|lines| origin(plain, lines, slot));
        below.or_else(|| match &line.step {
            Step::Name { into, place } if *into == slot => {
                // Only a loop counts with a number of its own.
                let is_item = matches!(place.path.as_slice(), [Link::Item(at)]
                    if plain.body.slots[*at].name.is_none() && plain.body.slots[*at].changes);

                Some(match is_item {
                    true => Origin::Item(place.root),
                    false if place.path.is_empty() => Origin::Same(place.root),
                    false => Origin::Part(place.root),
                })
            }

            Step::Call { into: Some(into), does: Does::Entry(_), args } if *into == slot => {
                args.get(1).map(|of| Origin::Item(*of))
            }

            step => {
                let mut fills = Uses::of(plain.body, step).fills.into_iter();
                let (_, from) = fills.find(|(into, _)| *into == slot)?;

                let is_text = plain.body.slots[slot].ty.bare() == &Type::Str;

                match from {
                    From::Inside(all) if is_text && matches!(step, Step::Call { .. }) => {
                        all.first().map(|of| Origin::Piece(*of))
                    }
                    From::Inside(all) => all.first().map(|of| Origin::Part(*of)),
                    From::Same(of) => Some(Origin::Same(of)),
                    _ => None,
                }
            }
        })
    })
}

/// The first line behind this one that needs a slot.
fn needed(lines: &[Line], slot: Slot, number: usize) -> Option<Span> {
    lines.iter().find_map(|line| {
        let is_end = matches!(line.step, Step::Call { does: Does::LetGo, .. });
        let is_user = line.number > number && !is_end && line.step.slots().contains(&slot);
        let below = || line.step.below().into_iter().find_map(|lines| needed(lines, slot, number));
        is_user.then_some(line.span).or_else(below)
    })
}
