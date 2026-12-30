//! What costs least for each slot, before anybody looks whether it holds.

use crate::homes::choosing::deciding::Deciding;
use crate::homes::choosing::uses::From;
use crate::homes::held::{Kind, Layer};
use crate::homes::reach::is_object;
use crate::program::Mode;
use crate::steps::{Kind as Holds, Make, Slot, Step};
use crate::types::Type;

impl Deciding<'_> {
    /// What a slot is by the words of the program, or what would cost least where there are none.
    pub fn begins(&self, slot: Slot) -> Kind {
        let kept = &self.body.slots[slot];
        let is_object = is_object(&kept.ty);
        let part = |line: usize| self.uses[line].changed_part == Some(slot);
        let temporary = matches!(self.fills[slot].as_slice(), [(line, _)] if part(*line));

        match kept.given {
            None if temporary && kept.name.is_none() => Kind::Change(Layer::Data),
            Some(Mode::Mutable) if kept.is_view => Kind::Change(Layer::Data),
            Some(_) if kept.is_view => Kind::View(Layer::Data),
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

        if self.guests[slot] {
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

        // A literal None takes the representation of its destination.
        let destination = all.is_empty()
            && kept.name.is_none()
            && matches!(kept.ty, Type::Maybe(_))
            && self.fills[slot].len() == 1;
        let is_new = (!all.is_empty() || destination) && all.iter().all(|from| *from == From::New);
        if is_new && is_object {
            Kind::Own
        } else {
            plain
        }
    }

    /// Where the values of a slot come from, through all that only pass them on.
    fn roughly(&self, slot: Slot, seen: &mut Vec<Slot>, all: &mut Vec<From>) {
        for (line, from) in &self.fills[slot] {
            if matches!(self.lines[*line].step, Step::Make { what: Make::Nothing, .. }) {
                continue;
            }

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
}
