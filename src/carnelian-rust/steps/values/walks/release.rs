//! The release of a producer handle on every way out of a walk.

use super::Walk;
use crate::program::Iteration;
use crate::steps::writer::Writer;
use crate::steps::{Does, Line, Slot, Step};
use crate::types::Type;

impl Writer {
    /// The releases from left to right, ready to nest in acquisition order.
    pub(super) fn releases(&mut self, walk: &Walk<'_>) -> Vec<(Slot, Vec<Line>)> {
        match walk {
            Walk::Next { walk, fails, .. } => {
                let Type::Iterator(sig) = &self.slots[*walk].ty else { return Vec::new() };
                let raises = sig.raises.clone();
                let does = Does::Iterate(Iteration::Release);
                let args = vec![*walk];

                let closes = self.block(|writer| match fails {
                    Some(f) => writer.tries(None, (does, args), &raises, &f.how, f.exit),
                    None => writer.push(Step::Call { into: None, does, args }),
                });
                vec![(*walk, closes)]
            }

            Walk::Numbered { of, .. } | Walk::Applied { of, .. } => self.releases(of),
            Walk::Beside(parts) => parts.iter().flat_map(|part| self.releases(part)).collect(),
            _ => Vec::new(),
        }
    }

    /// Each source has its own exit, so an error closing one still retires the others.
    pub(super) fn walk_scope(&mut self, step: Step, cleanup: Vec<(Slot, Vec<Line>)>) {
        self.push(step);
        for (slot, closes) in cleanup.into_iter().rev() {
            // A later source can fail while being evaluated, before the loop begins.
            let acquired = self
                .lines
                .iter()
                .rposition(|line| matches!(line.step, Step::Name { into, .. } if into == slot));
            let Some(at) = acquired else { continue };
            let body = self.lines.split_off(at + 1);
            let way = self.way();
            self.push(Step::Scope { way, body, closes });
        }
    }
}
