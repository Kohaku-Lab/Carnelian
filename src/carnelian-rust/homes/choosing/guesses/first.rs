//! What costs least for each slot, before anybody looks whether it holds.

use crate::contracts::Use;
use crate::homes::choosing::deciding::Deciding;
use crate::homes::choosing::uses::{From, Want};
use crate::homes::held::{Kind, Layer};
use crate::homes::reach::{is_error, is_object};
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
            Some(Mode::Mutable) if kept.is_view || is_error(&kept.ty) => Kind::Change(Layer::Data),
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
        if kept.kind == Holds::Reading {
            return Kind::View(Layer::Data);
        }
        if kept.kind == Holds::Projected {
            return if self.changes_it(slot, &mut Vec::new()) {
                Kind::Change(Layer::Data)
            } else {
                Kind::View(Layer::Data)
            };
        }

        if kept.kind != Holds::Value || kept.is_own {
            return Kind::Own;
        }

        if matches!(kept.ty, Type::Iterator(_)) {
            return Kind::Value;
        }
        if self.guests[slot] {
            return self.guest(slot);
        }
        if kept.ty.is_plain() || self.captured[slot] {
            return plain;
        }

        let mut all = Vec::new();
        self.roughly(slot, &mut vec![slot], &mut all);
        if !all.is_empty() && all.iter().all(|from| matches!(from, From::Inside(_) | From::Same(_)))
        {
            if kept.is_part && self.changes_it(slot, &mut Vec::new()) {
                return Kind::Change(Layer::Data);
            }
            let is_there = kept.is_part || self.in_enums[slot];
            let is_data = is_there || kept.is_view || !is_object;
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

    /// What is lent with things right in it is that very borrow until a name for one of them has to be known.
    fn guest(&self, slot: Slot) -> Kind {
        let mut roots = vec![slot];

        while let Some(&last) = roots.last() {
            let next = match self.fills[last].as_slice() {
                [(line, _)] => match &self.lines[*line].step {
                    Step::Call { args, .. } => args[0],
                    Step::Name { place, .. } => place.root,
                    _ => break,
                },
                _ => break,
            };

            if roots.contains(&next) {
                break;
            }
            roots.push(next);
        }

        let given = roots.last().and_then(|root| self.body.slots[*root].given);
        match given {
            Some(Mode::Mutable) if self.body.slots[slot].ty.has_own_parts() => {
                Kind::Change(Layer::Data)
            }
            _ => Kind::Item,
        }
    }

    /// Whether some line changes what a slot has, by this name or by another one for it.
    fn changes_it(&self, slot: Slot, seen: &mut Vec<Slot>) -> bool {
        if seen.contains(&slot) {
            return false;
        }
        seen.push(slot);

        if self.body.slots[slot].kind == Holds::Projected {
            for line in &self.lines {
                if let Step::Name { into, place } = &line.step {
                    if place.root == slot
                        && self.body.slots[*into].kind == Holds::Projected
                        && self.changes_it(*into, seen)
                    {
                        return true;
                    }
                }
            }
        }

        let mut wants = self.uses.iter().flat_map(|uses| &uses.wants);
        wants.any(|(one, want)| {
            *one == slot
                && match want {
                    Want::Use(how) => *how == Use::Change,
                    Want::Name(into) => self.changes_it(*into, seen),
                    Want::Pointer => false,
                }
        })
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
