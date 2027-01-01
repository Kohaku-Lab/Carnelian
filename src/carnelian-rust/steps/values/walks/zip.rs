//! Equal lengths are checked when a source ends, not when the loop starts.

use super::{Got, Walk};
use crate::steps::writer::Writer;
use crate::steps::{Line, Make, Slot, Step, Way};
use crate::types::Type;

impl Writer {
    /// Each source advances once, from left to right, until the first missing item.
    pub(super) fn zipped(&mut self, all: &[Walk], strict: Option<Slot>, end: Way) -> Got {
        let Some(on) = strict else {
            return Got::Several(all.iter().map(|one| self.next(one, end)).collect());
        };
        let mut items = Vec::new();
        for (i, walk) in all.iter().enumerate() {
            let yes = self.block(|writer| {
                if i == 0 {
                    writer.check_rest(all);
                    writer.leave(end, None);
                } else {
                    writer.mismatch(i, "shorter");
                }
            });

            let no = self.block(|writer| writer.leave(end, None));
            let exhausted = Way::Behind(self.way());
            let at = self.lines.len();
            items.push(self.next(walk, exhausted));
            let check = Step::Choose { on, yes, no };
            when_exhausted(&mut self.lines[at..], exhausted, &check);
        }
        Got::Several(items)
    }

    /// If the first source ends, only one more item is needed to disprove equal lengths.
    fn check_rest(&mut self, all: &[Walk]) {
        for (i, walk) in all.iter().enumerate().skip(1) {
            let way = self.way();
            let body = self.block(|writer| {
                writer.next(walk, Way::Behind(way));
                writer.mismatch(i, "longer");
            });
            self.push(Step::Scope { way, body, closes: Vec::new() });
        }
    }

    /// A length mismatch names the source that could not be paired.
    fn mismatch(&mut self, i: usize, how: &str) {
        let message = format!("zip argument {} is {how} than argument 1", i + 1);
        let text = self.make(Make::Text(message), Type::Str);
        self.leave(Way::Stop, Some(text));
    }
}

/// All paths where a nested source has no further item.
fn when_exhausted(lines: &mut [Line], exhausted: Way, check: &Step) {
    for line in lines {
        if matches!(line.step, Step::Leave { to, .. } if to == exhausted) {
            line.step = check.clone();
        } else {
            for block in line.step.below_mut() {
                when_exhausted(block, exhausted, check);
            }
        }
    }
}
