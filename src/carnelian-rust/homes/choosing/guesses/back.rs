//! What happens to a guess that does not hold: a pointer, or a value of its own.

use crate::homes::choosing::deciding::Deciding;
use crate::homes::choosing::uses::From;
use crate::homes::held::Kind;
use crate::homes::reach::is_object;
use crate::steps::{Link, Shape, Slot, Step};
use crate::types::Type;

impl Deciding<'_> {
    /// Lets a slot be a pointer, or a value of its own. What it only was another name for, too.
    pub fn goes_back(&mut self, slot: Slot) {
        // What stands in an enum never changes, so that a copy is as good where a borrow does not last.
        if let Some(part) = self.lent_by_enum(slot) {
            self.shares_with_names(part);
            return;
        }

        let is_object = is_object(&self.body.slots[slot].ty);
        // A copy out of an enum is an ordinary object. Only an item of a list or a dict is known by its place.
        let is_part = self.body.slots[slot].is_part && !self.is_whole(slot, &mut Vec::new());
        let is_known = is_part || self.guests[slot];

        self.kinds[slot] = match (is_known, is_object) {
            (true, _) => Kind::Item,
            (false, true) => Kind::Shared,
            (false, false) => Kind::Value,
        };
        if self.kinds[slot] == Kind::Item {
            self.keeps_names(slot);
        }

        for (_, from) in &self.fills[slot] {
            if let From::Inside(roots) = from {
                for &root in roots {
                    let ty = &self.body.slots[root].ty;
                    if matches!(ty, Type::Maybe(_))
                        && self.kinds[root] == Kind::Own
                        && self.is_guess(root)
                    {
                        self.kinds[root] = Kind::Shared;
                    }
                }
            }

            if let From::Same(other) = from {
                let kept = &self.body.slots[*other];
                let is_said = kept.is_own || kept.given.is_some();
                if self.kinds[*other] == Kind::Own && !is_said && is_object {
                    self.kinds[*other] = Kind::Shared;
                }
            }
        }
    }

    /// The part of an enum that a slot leads to, or is, while that is still a borrow.
    fn lent_by_enum(&self, slot: Slot) -> Option<Slot> {
        let mut part = slot;
        let mut seen = vec![slot];

        while self.in_enums[part] {
            let next = self.fills[part].iter().find_map(|(_, from)| match from {
                From::Inside(roots) => roots.iter().copied().find(|root| self.in_enums[*root]),
                From::Same(other) => Some(*other),
                _ => None,
            });

            match next.filter(|next| !seen.contains(next)) {
                Some(next) => {
                    seen.push(next);
                    part = next;
                }
                None => return matches!(self.kinds[part], Kind::View(_)).then_some(part),
            }
        }

        None
    }

    /// Lets the copy of a part be an object of its own, and each other name for that part a pointer to it.
    fn shares_with_names(&mut self, part: Slot) {
        let mut open = vec![part];

        while let Some(slot) = open.pop() {
            self.kinds[slot] = Kind::Shared;
            let names = (0..self.kinds.len()).filter(|other| {
                matches!(self.kinds[*other], Kind::View(_)) && self.names_all_of(*other, slot)
            });
            open.extend(names);
        }
    }

    /// Whether a slot can be all that one part of an enum is.
    fn is_whole(&self, slot: Slot, seen: &mut Vec<Slot>) -> bool {
        if !self.in_enums[slot] || seen.contains(&slot) {
            return false;
        }
        seen.push(slot);

        let is_part = |line: usize| {
            matches!(self.lines[line].step, Step::Open { shape: Shape::Variant { .. }, .. })
        };
        self.fills[slot].iter().any(|(line, _)| is_part(*line))
            || (0..self.kinds.len())
                .any(|other| self.names_all_of(slot, other) && self.is_whole(other, seen))
    }

    /// Whether a slot is another name for all of what is in `other`, also where that is known not to be `None`.
    fn names_all_of(&self, slot: Slot, other: Slot) -> bool {
        self.fills[slot].iter().any(|(line, from)| match &self.lines[*line].step {
            Step::Open { on, shape: Shape::Some, .. } => *on == other,
            Step::Name { place, .. } if matches!(place.path.as_slice(), [Link::Known]) => {
                place.root == other
            }
            _ => *from == From::Same(other),
        })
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
            let is_borrow = matches!(self.kinds[other], Kind::View(_) | Kind::Change(_));

            if kept.is_part && is_borrow && self.is_guess(other) {
                self.kinds[other] = Kind::Item;
                self.keeps_names(other);
            } else if is_borrow && self.is_guess(other) {
                // Another name for the whole thing has to know of the names for its parts, too.
                self.goes_back(other);
            } else if self.kinds[other] == Kind::Own && self.is_guess(other) {
                self.kinds[other] = Kind::Shared;
            }
        }
    }
}
