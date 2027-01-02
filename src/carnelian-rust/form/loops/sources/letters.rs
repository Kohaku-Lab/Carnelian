//! When a text cursor and every use of its items can work directly with Rust characters.

use std::collections::{BTreeSet, HashMap};

use crate::homes::{Home, Homes};
use crate::program::Comparison;
use crate::steps::{Body, Does, Kind, Line, Make, Shape, Slot, Step};
use crate::types::builtins::Method;
use crate::types::Type;

/// A comparison needs both sides in the same representation. If one side needs text,
/// every name and cursor connected to it must also stay with text slices.
#[derive(Default)]
struct Together {
    neighbors: HashMap<Slot, Vec<Slot>>,
    text: BTreeSet<Slot>,
}

/// Only a walk can start a group. A literal on its own never changes type.
pub(super) fn letters(body: &Body, homes: &Homes) -> BTreeSet<Slot> {
    let walks =
        body.slots.iter().enumerate().filter_map(|(i, kept)| kept.walks_text().then_some(i));
    let mut walks = walks.peekable();
    if walks.peek().is_none() {
        return BTreeSet::new();
    }
    let mut uses = Together::default();
    uses.collect(&body.lines, body, homes);

    let mut found = BTreeSet::new();
    for walk in walks {
        if !uses.neighbors.contains_key(&walk) {
            continue;
        }
        let mut group = BTreeSet::new();
        let mut todo = vec![walk];
        while let Some(next) = todo.pop() {
            if group.insert(next) {
                todo.extend(uses.neighbors.remove(&next).unwrap_or_default());
            }
        }

        if group.is_disjoint(&uses.text) {
            found.extend(group);
        }
    }
    found
}

impl Together {
    /// Two slots which have to agree.
    fn pair(&mut self, a: Slot, b: Slot) {
        self.neighbors.entry(a).or_default().push(b);
        self.neighbors.entry(b).or_default().push(a);
    }

    /// An unrecognized use keeps the ordinary slice representation.
    fn collect(&mut self, lines: &[Line], body: &Body, homes: &Homes) {
        let character = |i: Slot| body.slots[i].kind == Kind::Character;
        let view = |i: Slot| {
            let kept = &body.slots[i];
            kept.ty == Type::Str
                && !kept.changes
                && !kept.lambda
                && kept.given.is_none()
                && matches!(homes.kinds[i], Home::View(_))
        };

        for line in lines {
            for block in line.step.below() {
                self.collect(block, body, homes);
            }

            match &line.step {
                Step::Call { does: Does::Walk | Does::WalkBack, args, .. } => {
                    self.text.extend(args);
                }
                Step::Call { does: Does::Next { .. }, into: Some(to), args } if character(*to) => {
                    self.pair(args[0], *to);
                }

                Step::Open { on, shape: Shape::Some, parts, .. } if character(*on) => {
                    for part in parts.iter().flatten() {
                        self.pair(*on, *part);
                        if !view(*part) {
                            self.text.insert(*part);
                        }
                    }
                }

                Step::Name { into, place }
                    if place.path.is_empty() && view(*into) && view(place.root) =>
                {
                    self.pair(*into, place.root);
                }

                Step::Call { does: Does::Part(Method::IsAlnum | Method::IsAscii), .. } => {}
                Step::Call {
                    does: Does::Compare(Comparison::Equal | Comparison::Differs),
                    args,
                    ..
                } if view(args[0]) && view(args[1]) => self.pair(args[0], args[1]),
                Step::Make { into, what: Make::Text(s) }
                    if view(*into) && s.chars().count() == 1 => {}
                Step::Rust(_) => self.text.extend(0..body.slots.len()),
                _ => self.text.extend(line.step.slots()),
            }
        }
    }
}
