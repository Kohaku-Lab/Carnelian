//! How a slot goes to each line that uses it, by the kinds of now.

use crate::contracts::{Runs, Use};
use crate::homes::choosing::borrowing::Borrowing;
use crate::homes::choosing::deciding::Deciding;
use crate::homes::choosing::uses::Want;
use crate::homes::held::{Held, Kind, Layer};
use crate::homes::reach::is_object;
use crate::steps::Kind as SlotKind;
use crate::steps::{Does, Link, Slot, Step};
use crate::types::Type;

impl Deciding<'_> {
    /// Whether nothing uses a slot after the argument at `at` of a line, and nothing borrows from it.
    fn is_last(&self, line: usize, at: usize, slot: Slot, borrowing: &Borrowing) -> bool {
        let wants = &self.uses[line].wants;
        !self.behind[line][slot]
            && wants[at + 1..].iter().all(|(other, _)| *other != slot)
            && !borrowing.is_borrowed(self, slot, line)
    }

    /// How a slot goes to the argument at `at` of a line, or `None` where its kind does not do.
    pub(super) fn how(
        &self,
        line: usize,
        at: usize,
        slot: Slot,
        want: Want,
        borrowing: &Borrowing,
    ) -> Option<Held> {
        let kind = self.kinds[slot];
        let kept = &self.body.slots[slot];
        let named_iter = kept.name.is_some() && matches!(kept.ty, Type::Iterator(_));
        if named_iter && matches!(want, Want::Name(_) | Want::Use(Use::Keep)) {
            if kept.kind == crate::steps::Kind::Prepared {
                return Some(Held::Move);
            }
            return Some(Held::Copy);
        }
        let is_last = self.is_last(line, at, slot, borrowing);
        let is_fixed = !is_object(&self.body.slots[slot].ty);

        // A place for this call, of what nobody keeps or changes.
        let is_there = self.in_enums[slot] && kind == Kind::View(Layer::Data);
        if want == Want::Pointer && is_there && !is_fixed && self.calls(line) {
            return Some(Held::Lend);
        }

        let want = match want {
            Want::Use(Use::Look) if self.compares_handles(line, slot) => Want::Pointer,
            _ => want,
        };

        // An option that goes straight to a shared position has the pointer inside it.
        let shared = want == Want::Use(Use::Keep)
            || matches!(want, Want::Name(into) if self.kinds[into] == Kind::Shared);
        if shared
            && !self.taken[slot]
            && kind == Kind::Own
            && self.is_guess(slot)
            && matches!(self.body.slots[slot].ty, Type::Maybe(_))
        {
            return None;
        }

        match want {
            Want::Pointer if is_fixed => Some(Held::Borrow),
            Want::Pointer => match kind {
                Kind::Own | Kind::View(Layer::Data) | Kind::Change(Layer::Data) => None,
                _ => Some(Held::Lend),
            },
            Want::Use(wants) => kind.held(wants, is_last, is_fixed),

            // Whoever borrows from it later does so by the new name.
            Want::Name(into) => {
                let is_handed_on = matches!(kind, Kind::Change(_)) && kind == self.kinds[into];
                let is_last = is_last || is_handed_on && !self.behind[line][slot];
                // An error never changes, so that a second one is as good.
                let is_error = matches!(kept.kind, SlotKind::Error(_));
                match (kind, self.kinds[into]) {
                    (Kind::Own | Kind::Value, Kind::Own | Kind::Value | Kind::Shared)
                        if is_error && !is_last =>
                    {
                        Some(Held::Copy)
                    }
                    (_, other) => kind.named(other, is_last),
                }
            }
        }
    }

    /// Whether a borrowing input moves into the result, rather than being borrowed in turn.
    pub(in crate::homes::choosing) fn transfers_borrow(&self, result: Slot, input: Slot) -> bool {
        let borrowing = self.body.slots[input].ty.foreign().is_some_and(|one| one.borrows);
        let moved = (input, Want::Use(Use::Take));
        borrowing
            && self.fills[result].iter().any(|(line, _)| self.uses[*line].wants.contains(&moved))
    }

    /// Whether a line calls something of the program.
    fn calls(&self, line: usize) -> bool {
        let (Step::Call { does, .. } | Step::Try { does, .. }) = &self.lines[line].step else {
            return false;
        };
        matches!(does.itself(), Does::Function { .. } | Does::Method { .. } | Does::Static { .. })
    }

    /// Both sides must agree on the pointer inside `Some`, including when the other side is a list item.
    fn compares_handles(&self, line: usize, slot: Slot) -> bool {
        let uses = &self.uses[line];
        let ty = &self.body.slots[slot].ty;
        if !uses.runs.contains(&Runs::Equals) {
            return false;
        }
        if matches!(ty, Type::Maybe(_)) {
            return is_object(ty);
        }

        matches!(ty, Type::Class(..))
            && uses.wants.iter().any(|(other, _)| {
                *other != slot
                    && self.body.slots[*other].ty == *ty
                    && matches!(
                        self.kinds[*other],
                        Kind::Shared | Kind::View(Layer::Pointer) | Kind::Change(Layer::Pointer)
                    )
            })
    }

    /// Whether a line names what stands right in something for somebody who changes it.
    fn lends_a_part(&self, line: usize) -> bool {
        let Step::Name { into, place } = &self.lines[line].step else { return false };
        let is_changed = self.kinds[*into] == Kind::Change(Layer::Data);
        !place.path.is_empty() && self.body.slots[*into].is_part && is_changed
    }

    /// The last use of an option can supply its payload without creating a second owner.
    fn moves_payload(&self, line: usize, borrowing: &Borrowing) -> bool {
        let Step::Name { into, place } = &self.lines[line].step else { return false };
        let root = place.root;
        matches!(place.path.as_slice(), [Link::Known])
            && self.taken[*into]
            && self.body.slots[*into].ty.foreign().is_some_and(|one| !one.is_copy)
            && matches!(self.body.slots[root].ty, Type::Maybe(_))
            && matches!(self.kinds[root], Kind::Shared | Kind::Value | Kind::Own)
            && self.kinds[root] == self.kinds[*into]
            && self.is_last(line, 0, root, borrowing)
    }

    /// How each slot goes on at a line. A word that does not hold was refused before.
    pub(super) fn held(&self, line: usize, borrowing: &Borrowing) -> Vec<(Slot, Held)> {
        let wants = self.uses[line].wants.iter().enumerate();
        let how = |(at, (slot, want)): (usize, &(Slot, Want))| {
            if at == 0 && self.lends_a_part(line) {
                return (*slot, Held::BorrowMut);
            }
            if at == 0 && self.moves_payload(line, borrowing) {
                return (*slot, Held::Move);
            }
            (*slot, self.how(line, at, *slot, *want, borrowing).unwrap_or(Held::Lend))
        };
        wants.map(how).collect()
    }
}
