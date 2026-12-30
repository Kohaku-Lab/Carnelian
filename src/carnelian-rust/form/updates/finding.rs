//! Adjacent computations that end in the place they read.

use std::collections::BTreeMap;

use crate::form::rust::Expr;
use crate::homes::{Home, Homes};
use crate::program::Op;
use crate::source::Span;
use crate::steps::{Body, Does, Line, Link, Make, Place, Slot, Step};
use crate::types::Type;

/// A step absorbed into its operation or the operation taking its place.
#[derive(Clone, Debug)]
pub(crate) enum Update {
    Absorbed,
    Read(Slot),
    Change(Place, Span, Option<Expr>),
    Pieces(Slot, super::pieces::Pieces),
    Letters { text: Slot, at: usize },
    Letter(String),
    Group(Slot, Slot, Slot),
    Count(Place, i64, i64),
}

/// The steps that have another spelling when an update has exclusive access.
#[derive(Default)]
pub struct Updates(pub(super) BTreeMap<usize, Update>);

impl Updates {
    /// The old value and the result must both be used only by this update.
    pub fn new(body: &Body, homes: &Homes) -> Self {
        let mut reads = vec![0; body.slots.len()];
        for &(slot, _) in homes.held.iter().flatten() {
            reads[slot] += 1;
        }

        let mut updates = Self::default();
        updates.collect(&body.lines, body, homes, &reads);
        updates
    }

    /// The replacement of the line with this number, if any.
    pub(crate) fn at(&self, number: usize) -> Option<Update> {
        self.0.get(&number).cloned()
    }

    /// A read that no longer needs a separate borrow.
    pub(crate) fn opens(&self, first: usize, root: Slot) -> bool {
        !matches!(self.0.get(&first), Some(Update::Read(of)) if *of == root)
    }

    /// A literal made just for the right side of this operation.
    fn number(&mut self, line: &Line, right: Slot, body: &Body, reads: &[usize]) -> Option<Expr> {
        let Step::Make { into, ref what } = line.step else { return None };
        if into != right || reads[right] != 1 || body.slots[right].name.is_some() {
            return None;
        }

        let value = match what {
            Make::Int(n) => Expr::Int(*n),
            Make::Float(n) => Expr::Float(*n),
            _ => return None,
        };
        self.0.insert(line.number, Update::Absorbed);
        Some(value)
    }

    /// The operations of a block, never combining lines from different blocks.
    fn collect(&mut self, lines: &[Line], body: &Body, homes: &Homes, reads: &[usize]) {
        for (at, line) in lines.iter().enumerate() {
            for block in line.step.below() {
                self.collect(block, body, homes, reads);
            }

            match &line.step {
                Step::Make { what: Make::Text(_) | Make::Bytes(_), .. } => {
                    self.pieces(&lines[at..], body, reads)
                }
                Step::Make { what: Make::List(_), .. } => self.group(&lines[at..], body, reads),
                Step::Make { what: Make::Int(_), .. } => self
                    .letters(&lines[at..], body, homes)
                    .or_else(|| self.count(&lines[at..], body, homes, reads)),
                _ => None,
            };

            let Step::Put { place, from } = &line.step else { continue };
            let Some(first) = homes.edits[line.number] else { continue };
            let Some((call, before)) = lines[..at].split_last() else { continue };
            if reads[*from] != 1 || body.slots[*from].name.is_some() {
                continue;
            }

            let Some((old, right)) = operation(body, call, *from) else { continue };
            let span = if place.path.is_empty() {
                if place.root != old || first != call.number || homes.kinds[old] != Home::Value {
                    continue;
                }

                if body.slots[old].ty != Type::Str || !suffix(body, right, before) {
                    continue;
                }
                call.span
            } else {
                if reads[old] != 1 || body.slots[old].changes {
                    continue;
                }
                let Some(span) = same_place(body, place, old, first, before) else { continue };
                self.0.insert(first, Update::Read(place.root));
                span
            };

            let by = before.last().and_then(|line| self.number(line, right, body, reads));
            self.0.insert(call.number, Update::Change(place.clone(), span, by));
            self.0.insert(line.number, Update::Absorbed);
        }
    }
}

/// Only the built-in operations that produce a fresh scalar or text can replace an old value here.
fn operation(body: &Body, call: &Line, from: Slot) -> Option<(Slot, Slot)> {
    let Step::Call { does, into: Some(into), args } = &call.step else { return None };
    let [left, right] = args.as_slice() else { return None };
    let ty = &body.slots[*left].ty;
    if *into != from || left == right || ty != &body.slots[from].ty {
        return None;
    }

    match (does, ty) {
        (Does::Join, Type::Str)
        | (Does::Compute(Op::Add | Op::Subtract | Op::Multiply), Type::Int | Type::Float) => {
            Some((*left, *right))
        }
        _ => None,
    }
}

/// A suffix that stands in a variable already, or a literal at this operation.
fn suffix(body: &Body, right: Slot, before: &[Line]) -> bool {
    body.slots[right].name.is_some()
        || matches!(before.last().map(|line| &line.step), Some(Step::Make { into, what: Make::Text(_) }) if *into == right)
}

/// A read may pass a literal, not a call or even another lookup that could stop first.
fn same_place(body: &Body, place: &Place, old: Slot, first: usize, lines: &[Line]) -> Option<Span> {
    let (last, before) = lines.split_last()?;
    let read = match &last.step {
        Step::Make { what: Make::Text(_) | Make::Int(_) | Make::Float(_), .. } => before.last(),
        _ => Some(last),
    };
    let Line { number, step: Step::Name { into, place: found }, span } = read? else {
        return None;
    };
    if *number != first || *into != old || place.root != found.root {
        return None;
    }

    let same = match (place.path.as_slice(), found.path.as_slice()) {
        ([Link::Field(a)], [Link::Field(b)]) => a == b,
        ([Link::Item(a)], [Link::Item(b)]) => a == b,
        ([Link::Key(a)], [Link::Key(b)]) => a == b && simple_key(&body.slots[*a].ty),
        _ => false,
    };
    same.then_some(*span)
}

/// A second lookup could call a user method on a key. Those calls cannot be removed.
fn simple_key(ty: &Type) -> bool {
    match ty {
        Type::Int | Type::Str | Type::Bytes | Type::Bool | Type::BigInt | Type::Sized(_) => true,
        Type::Tuple(parts) => parts.iter().all(simple_key),
        _ => false,
    }
}
