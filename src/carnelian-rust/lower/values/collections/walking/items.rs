//! The pattern for each item of what is gone through.

use std::collections::HashSet;

use crate::lower::declarations::Lowerer;
use crate::lower::forms::Expr;
use crate::lower::statements::in_tuple;
use crate::lower::values::Rep;
use crate::program::{self, Slot, VarId};

/// How an item is taken from what holds it.
#[derive(Clone, Copy, PartialEq)]
pub enum By {
    /// The item itself.
    Value,
    /// A reference to it.
    Reference,
    /// A reference to a reference to it.
    Twice,
    /// A reference to a piece of a text.
    Piece,
    /// A reference that can change it.
    Change,
}

/// What is known while the parts of a source are gone through.
pub struct Walk<'a> {
    /// The variables for the items that are still to come.
    pub items: std::slice::Iter<'a, Slot>,
    /// The variables that the body looks at.
    pub used: &'a HashSet<VarId>,
    /// The places that the body changes.
    pub changed: &'a [program::Expr],
}

impl Lowerer<'_> {
    /// The pattern for the next item, which is held as it is taken.
    pub fn item(&mut self, walk: &mut Walk, by: By) -> String {
        match walk.items.next() {
            Some(Slot::One(item)) => self.item_of(item, walk, by),
            Some(slot) => {
                // A small tuple is copied, and names look into any other.
                let is_plain =
                    !slot.has_list() && slot.vars().iter().all(|var| self.types[*var].is_plain());
                let (inner, sign) = match by {
                    By::Reference if is_plain => (By::Value, "&"),
                    By::Twice if is_plain => (By::Value, "&&"),
                    By::Twice => (By::Reference, "&"),
                    by => (by, ""),
                };

                format!("{sign}{}", self.parts_of(slot, walk, inner))
            }

            None => "_".to_owned(),
        }
    }

    /// The items of a new list that a function lends, which are references to what stays elsewhere.
    pub fn lent_items(
        &mut self,
        of: &program::Expr,
        walk: &mut Walk,
        chained: bool,
    ) -> Option<(String, Expr)> {
        let (list, is_slice) = self.lent_list(of)?;

        let next = walk.items.as_slice().first().cloned();
        let pattern = self.item(walk, By::Reference);
        if let (Some(Slot::One(next)), true) = (next, is_slice) {
            self.reps[next] = Rep::Slice;
        }

        let list = if chained { list.method("into_iter", vec![]) } else { list };
        Some((pattern, list))
    }

    /// The pattern for the parts of a tuple. Rust gives a reference to each when it has one to the whole.
    fn parts_of(&mut self, slot: &Slot, walk: &Walk, by: By) -> String {
        let var = match slot {
            Slot::Several(slots) => {
                let parts = slots.iter().map(|slot| self.parts_of(slot, walk, by));
                return in_tuple(parts.collect());
            }

            Slot::List(slots, span) => {
                let list = self.plan.fresh("row");
                let mutable = by == By::Change;
                let inner = if mutable { By::Change } else { By::Reference };
                let at = self.first.len();
                let parts = slots.iter().map(|slot| self.parts_of(slot, walk, inner)).collect();
                let line = self.list_pattern(&list, parts, mutable, *span);
                self.first.insert(at, line);
                return list;
            }
            Slot::One(var) => *var,
        };

        let is_plain = self.reps[var] == Rep::Plain;
        if !walk.used.contains(&var) {
            return "_".to_owned();
        }

        match by {
            By::Value if !is_plain => self.reps[var] = Rep::Place,
            By::Value => {}
            _ if is_plain => {
                self.derefs.insert(var);
            }
            By::Change => self.reps[var] = Rep::MutRef,
            _ => self.reps[var] = Rep::Ref,
        }
        self.plan.rust(var)
    }

    /// Whether the body changes something in an item.
    pub fn slot_changes(&self, slot: &Slot) -> bool {
        slot.vars().iter().any(|var| self.plan.changes(*var))
    }

    /// The pattern for an item with one name.
    fn item_of(&mut self, item: &VarId, walk: &Walk, by: By) -> String {
        let is_plain = self.reps[*item] == Rep::Plain;

        if !is_plain {
            self.reps[*item] = match by {
                By::Value => Rep::Place,
                By::Reference | By::Twice => Rep::Ref,
                By::Piece => Rep::Slice,
                By::Change => Rep::MutRef,
            };
        }
        if !walk.used.contains(item) {
            return "_".to_owned();
        }

        let rust = self.plan.rust(*item);
        match by {
            By::Value | By::Change => rust,
            By::Reference if !is_plain => rust,
            _ => format!("&{rust}"),
        }
    }
}

impl Walk<'_> {
    /// Whether the body changes something in what is gone through.
    pub fn disturbs(&self, source: &program::Expr) -> bool {
        self.changed.iter().any(|place| source.is_touched_by(place))
    }

    /// Whether the body changes the next item where it is.
    pub fn next_changes(&self, lowerer: &Lowerer) -> bool {
        self.items.as_slice().first().is_some_and(|item| lowerer.slot_changes(item))
    }
}

/// A number that says its type.
pub fn typed(number: Expr) -> Expr {
    match number {
        Expr::Int(number) => Expr::Name(format!("{number}_i64")),
        number => number,
    }
}
