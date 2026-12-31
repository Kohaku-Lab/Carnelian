//! Whether a borrow is still needed at a line, on the ways that go on from there.

use crate::homes::choosing::borrowing::Borrowing;
use crate::homes::choosing::deciding::Deciding;
use crate::homes::held::Kind;
use crate::steps::Slot;

impl Borrowing {
    /// Whether something borrows from a slot at a line.
    pub fn is_borrowed(&self, of: &Deciding, slot: Slot, line: usize) -> bool {
        // A reference to what stands by itself ends with its last use on each way. What is behind a pointer is
        // closed where the block is over.
        let by_ways = matches!(of.kinds[slot], Kind::Own | Kind::Value);
        self.borrowers(slot, line)
            .any(|one| !by_ways || self.is_needed(of, one, line, &mut Vec::new()))
    }

    /// The slots that borrow from this one for lines around this.
    fn borrowers(&self, slot: Slot, line: usize) -> impl Iterator<Item = Slot> + '_ {
        let all = self.leads.iter().zip(&self.ranges).enumerate();
        let borrows = all.filter(move |(_, (leads, range))| {
            leads.iter().any(|(root, _)| *root == slot)
                && range.is_some_and(|range| range.has(line))
        });
        borrows.map(|(one, _)| one)
    }

    /// Whether a borrow, or one that is made of it, is used at a line or on a way from there.
    fn is_needed(&self, of: &Deciding, slot: Slot, line: usize, seen: &mut Vec<Slot>) -> bool {
        if of.behind[line][slot] || of.captured[slot] {
            return true;
        }
        if of.uses[line].wants.iter().any(|(one, _)| *one == slot) {
            return true;
        }

        seen.push(slot);
        let all: Vec<Slot> = self.borrowers(slot, line).filter(|one| !seen.contains(one)).collect();
        all.into_iter().any(|one| self.is_needed(of, one, line, seen))
    }
}
