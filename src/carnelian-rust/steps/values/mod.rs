//! Values: a step for each part, from left to right, each worked out once.

mod calls;
mod crates;
mod making;
mod order;
mod places;
mod walks;

use crate::program::{Comparison, Expr, ExprKind, Logic};
use crate::steps::writer::Writer;
use crate::steps::{Does, Make, Slot, Step};
use crate::types::Type;

pub use calls::{gives_own, lent_by};
pub use walks::Got;

impl Writer {
    /// The slot that has a value. That of a variable is its own.
    pub fn value(&mut self, value: &Expr) -> Slot {
        let around = std::mem::replace(&mut self.span, value.span);

        let slot = match &value.kind {
            ExprKind::Local(var) if self.late.contains_key(var) => self.passed_local(*var),
            ExprKind::Local(var) if self.slots[*var].is_own || self.has_lent_parts(*var) => {
                let into = self.slot(value.ty.clone());
                let is_own = self.slots[*var].is_own;
                self.slots[into].is_lent = !is_own;
                self.slots[into].is_view = !is_own && self.slots[*var].is_view;
                self.holds(*var, into);
                into
            }

            ExprKind::Local(var) => *var,
            ExprKind::Own(inner) if matches!(value.ty, Type::Own(_)) => {
                let from = self.value(inner);
                self.hands_over(from)
            }
            ExprKind::Lend(inner)
            | ExprKind::Give(inner)
            | ExprKind::View(inner)
            | ExprKind::Own(inner) => self.value(inner),
            ExprKind::Open { value: inner, .. } => self.value(inner),

            ExprKind::Hold { var, value, body } => {
                self.value_into(*var, value);
                self.value(body)
            }

            ExprKind::Known(_)
            | ExprKind::Field { .. }
            | ExprKind::Part { .. }
            | ExprKind::Index { .. }
            | ExprKind::Entry { .. } => {
                let place = self.place(value);
                let into = self.slot(value.ty.clone());
                self.push(Step::Name { into, place });
                into
            }

            ExprKind::Logic { .. } | ExprKind::Choice { .. } => self.either(value),
            ExprKind::Handled { .. } | ExprKind::Leave(..) => self.rescued(value),
            _ => self.made_or_called(value),
        };

        self.span = around;
        slot
    }

    /// Whether a parameter is lent to be changed, and has things right inside of it that can have names.
    fn has_lent_parts(&self, var: Slot) -> bool {
        let kept = &self.slots[var];
        kept.is_view && kept.given.is_some_and(|mode| kept.ty.is_lent_as_place(mode))
    }

    /// Several values, one after the other.
    pub fn values(&mut self, values: &[Expr]) -> Vec<Slot> {
        values.iter().map(|value| self.value(value)).collect()
    }

    /// Two values in the order in which they are written, which may not be that of their names.
    pub fn as_written(&mut self, one: &Expr, other: &Expr) -> [Slot; 2] {
        if starts(other) < starts(one) {
            let second = self.value(other);
            return [self.value(one), second];
        }
        [self.value(one), self.value(other)]
    }

    /// Lets a slot be this value.
    pub fn value_into(&mut self, into: Slot, value: &Expr) {
        let from = self.value(value);
        self.name(into, from);
    }

    /// A value of which only one side is worked out.
    fn either(&mut self, value: &Expr) -> Slot {
        let into = self.slot(value.ty.clone());

        match &value.kind {
            ExprKind::Logic { op, left, right } => {
                let on = self.value(left);
                let other = self.block(|writer| writer.value_into(into, right));
                let known = self.block(|writer| writer.name(into, on));

                let (yes, no) = match op {
                    Logic::And => (other, known),
                    Logic::Or => (known, other),
                };
                self.push(Step::Choose { on, yes, no });
            }

            ExprKind::Choice { condition, yes, no } => {
                let on = self.value(condition);
                let yes = self.block(|writer| writer.value_into(into, yes));
                let no = self.block(|writer| writer.value_into(into, no));
                self.push(Step::Choose { on, yes, no });
            }
            _ => unreachable!("only these have two sides"),
        }
        into
    }

    /// Something new, or what a call gives.
    fn made_or_called(&mut self, value: &Expr) -> Slot {
        let made = self.literal(&value.kind).or_else(|| self.composed(&value.kind));
        if let Some(what) = made {
            return self.make(what, value.ty.clone());
        }
        if let Some(slot) = self.gathered(value) {
            return slot;
        }

        let own = gives_own(value);
        match self.does(value) {
            Some((does, args)) if own.is_some() => {
                let own = self.own_slot(own.unwrap_or_default());
                self.push(Step::Call { into: Some(own), does, args });
                let into = self.slot(value.ty.clone());
                self.holds(own, into);
                into
            }

            Some((does, args)) => {
                let into = self.call(does, args, value.ty.clone());
                self.slots[into].lent_by = lent_by(value);
                into
            }
            None => self.misses("this value"),
        }
    }

    /// Something new that needs nothing else.
    fn literal(&self, kind: &ExprKind) -> Option<Make> {
        Some(match kind {
            ExprKind::Int(number) => Make::Int(*number),
            ExprKind::BigInt(digits, base) => Make::BigInt(digits.clone(), *base),
            ExprKind::Float(number) => Make::Float(*number),
            ExprKind::Bool(value) => Make::Bool(*value),
            ExprKind::Text(text) => Make::Text(text.clone()),
            ExprKind::Bytes(bytes) => Make::Bytes(bytes.clone()),
            ExprKind::Nothing | ExprKind::Unit => Make::Nothing,

            ExprKind::Const(one) => {
                Make::Const { of: None, name: one.name.clone(), lazy: one.lazy }
            }
            ExprKind::ClassConst { of, name, lazy } => {
                Make::Const { of: Some(of.clone()), name: name.clone(), lazy: *lazy }
            }
            _ => return None,
        })
    }

    /// Something new with other values in it.
    fn composed(&mut self, kind: &ExprKind) -> Option<Make> {
        Some(match kind {
            ExprKind::Some(inner) => Make::Some(self.value(inner)),
            ExprKind::Tuple(parts) => Make::Tuple(self.values(parts)),
            ExprKind::List(items) => Make::List(self.values(items)),
            ExprKind::Set(items) => Make::Set(self.values(items)),
            ExprKind::Dict(entries) => {
                let entries = entries.iter().map(|(key, one)| (self.value(key), self.value(one)));
                Make::Dict(entries.collect())
            }

            ExprKind::Fields { class, args } => {
                Make::Object { class: class.clone(), fields: self.values(args) }
            }
            ExprKind::Variant { of, name, args } => {
                Make::Variant { of: of.clone(), name: name.clone(), parts: self.values(args) }
            }

            ExprKind::Closure(one) => {
                let captures = self.values(&one.looks);
                let loops = std::mem::take(&mut self.loops);
                let body = self.block(|writer| {
                    writer.lines(&one.body);
                    one.value.iter().for_each(|value| writer.gives(value));
                });
                self.loops = loops;

                Make::Closure {
                    params: one.params.clone(),
                    captures,
                    body,
                    gives: one.gives.clone(),
                }
            }
            _ => return None,
        })
    }

    /// A bool in a slot.
    pub fn bool(&mut self, value: bool) -> Slot {
        self.make(Make::Bool(value), Type::Bool)
    }

    /// An int in a slot.
    pub fn int(&mut self, value: i64) -> Slot {
        self.make(Make::Int(value), Type::Int)
    }

    /// What comes out when two slots are compared.
    pub fn compared(&mut self, op: Comparison, one: Slot, other: Slot) -> Slot {
        self.call(Does::Compare(op), vec![one, other], Type::Bool)
    }
}

/// Where the first part of a value stands.
fn starts(value: &Expr) -> usize {
    let mut first = value.span.start;
    value.walk(&mut |one| first = first.min(one.span.start));
    first
}
