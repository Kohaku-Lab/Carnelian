//! Looks and writes that one exclusive borrow could cover.

use crate::homes::choosing::borrowing::{touched, Borrowing};
use crate::homes::choosing::deciding::Deciding;
use crate::homes::choosing::ranges::Range;
use crate::steps::{Line, Step};

impl Borrowing {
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
                    if free && !touched(of, root, range, Some(root)) {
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
}
