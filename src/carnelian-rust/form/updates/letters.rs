//! One character at the start of every round of a walk from zero.

use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, StmtKind};
use crate::form::updates::finding::{Update, Updates};
use crate::homes::Homes;
use crate::steps::{Body, Does, Line, Link, Make, Shape, Slot, Step};
use crate::types::Type;

impl Updates {
    /// A range with a fixed text and exactly one step to the next character per round.
    pub(super) fn letters(&mut self, lines: &[Line], body: &Body, homes: &Homes) -> Option<()> {
        let [zero, range, repeat, ..] = lines else { return None };
        let Step::Make { into: first, what: Make::Int(0) } = &zero.step else { return None };
        let Step::Call { into: Some(walk), does: Does::Range { is_back: false }, args } =
            &range.step
        else {
            return None;
        };
        let Step::Loop { body: rounds, .. } = &repeat.step else { return None };
        if !matches!(args.as_slice(), [start, _] if start == first) {
            return None;
        }

        let (at, text) = indexed(rounds, *walk)?;
        if body.slots[text].ty != Type::Str
            || homes.quiet.binary_search(&(repeat.number, text)).is_err()
            || has_rust(rounds)
        {
            return None;
        }
        self.0.insert(range.number, Update::Letters { text, at });
        Some(())
    }
}

/// A hand-written step can invalidate an open iterator.
fn has_rust(lines: &[Line]) -> bool {
    lines.iter().any(|line| {
        matches!(line.step, Step::Rust(_)) || line.step.below().into_iter().any(has_rust)
    })
}

/// The first access is by the number just taken from this range.
fn indexed(lines: &[Line], walk: Slot) -> Option<(usize, Slot)> {
    let [next, open, name, read, ..] = lines else { return None };
    let Step::Call { into: Some(result), does: Does::Next { .. }, args } = &next.step else {
        return None;
    };
    let Step::Open { on, shape: Shape::Some, parts, .. } = &open.step else { return None };
    let Step::Name { into: index, place } = &name.step else { return None };
    if args != &[walk] || on != result || !place.path.is_empty() || parts != &[Some(place.root)] {
        return None;
    }

    let Step::Name { place, .. } = &read.step else { return None };
    let [Link::Item(i)] = place.path.as_slice() else { return None };
    (i == index).then_some((read.number, place.root))
}

impl Plain<'_> {
    /// Walk the text beside the range. The range still controls the loop and its exits.
    pub(super) fn letters(
        &mut self,
        line: &Line,
        walk: Slot,
        text: Slot,
        at: usize,
    ) -> Vec<StmtKind> {
        let name = self.names.fresh("letters");
        self.updates.0.insert(at, Update::Letter(name.clone()));
        let value = self.looked_at(text);
        let chars = self.help(Helper::Chars, vec![value]);
        let start = StmtKind::Let { name, mutable: true, ty: None, value: Some(chars) };
        let range = self.made(line);
        vec![start, self.fill(walk, range)]
    }

    /// An index beyond the text still stops at the original line, only when it is reached.
    pub(super) fn letter(&mut self, name: String, text: Slot, index: Slot, into: Slot) -> StmtKind {
        let args = vec![self.looked_at(text), self.name(index), self.places.line(self.span)];
        let slow = self.help(Helper::CharAt, args);
        let missing = Expr::Closure { params: vec![], value: Box::new(slow) };
        let next = Expr::Name(name).method("next", vec![]).method("unwrap_or_else", vec![missing]);
        let value = self.part(into, next);
        self.fill(into, value)
    }
}
