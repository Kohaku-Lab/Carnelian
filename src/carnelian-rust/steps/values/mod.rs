//! Values: a step for each part, from left to right, each worked out once.

mod calls;
mod classes;
mod crates;
mod making;
mod order;
mod places;
mod results;
mod walks;

use crate::program::{Comparison, Expr, ExprKind, Logic, ON_EXIT};
use crate::steps::closures::rename;
use crate::steps::writer::Writer;
use crate::steps::{param_of, Does, Make, Slot, Step};
use crate::types::Type;

pub use results::{gives_own, lent_by, own_result};
pub use walks::Got;

impl Writer {
    /// The slot that has a value. That of a variable is its own.
    pub fn value(&mut self, value: &Expr) -> Slot {
        let around = std::mem::replace(&mut self.span, value.span);
        let slot = match &value.kind {
            ExprKind::Local(var) => self.variable(*var, &value.ty),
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
            ExprKind::Acquire { var, value, body, release } => {
                self.acquired(*var, value, body, release.as_deref())
            }

            ExprKind::Known(_) if value.is_kind_read() => self.made_or_called(value),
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

            ExprKind::Logic { .. } | ExprKind::Choice { .. } | ExprKind::Fallback { .. } => {
                self.either(value)
            }
            ExprKind::Handled { .. } => self.rescued(value),
            _ => self.made_or_called(value),
        };

        self.span = around;
        slot
    }

    /// What a variable has now.
    fn variable(&mut self, var: Slot, ty: &Type) -> Slot {
        if self.late.contains_key(&var) {
            return self.passed_local(var);
        }

        let var = self.itself(var);
        let is_own = self.slots[var].is_own;
        if !is_own && !self.has_lent_parts(var) {
            return var;
        }

        let into = self.slot(ty.clone());
        self.slots[into].is_view = !is_own && self.slots[var].is_view;
        self.holds(var, into);
        into
    }

    /// The slot of a variable, or that of the parameter that it is only another name for.
    pub fn itself(&self, var: Slot) -> Slot {
        self.same.get(&var).copied().unwrap_or(var)
    }

    /// A stable binding to a loan can use its slot; a caught error retains all its names.
    pub fn is_same(&mut self, var: Slot, value: &Expr) -> bool {
        let of = match &value.kind {
            ExprKind::Local(of) => self.itself(*of),
            ExprKind::Lend(inner) | ExprKind::Give(inner) | ExprKind::View(inner) => {
                return self.is_same(var, inner)
            }
            _ => return false,
        };

        let (new, old) = (&self.slots[var], &self.slots[of]);
        if new.ty != old.ty || [var, of].iter().any(|one| self.rebound.contains(one)) {
            return false;
        }

        // The first line of a function may take what is lent by its own name.
        let is_lent = old.is_view && !old.ty.is_plain() && !self.has_lent_parts(of);
        let is_param = param_of(&self.slots, of).is_some() && param_of(&self.slots, var).is_none();
        let is_same = is_lent && is_param;
        if is_same {
            self.same.insert(var, of);
        } else {
            self.note_error_name(var, of);
        }
        is_same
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
            ExprKind::Fallback { .. } => self.fallback(value, Some(into)),
            _ => unreachable!("only these have two sides"),
        }
        into
    }

    /// Something new, or what a call gives.
    fn made_or_called(&mut self, value: &Expr) -> Slot {
        let made = self.literal(making::literal_kind(value)).or_else(|| self.composed(&value.kind));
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
            ExprKind::ClassConst { by: Some(by), .. } if self.has_kinds(&by.ty) => return None,
            ExprKind::ClassConst { of, name, lazy, .. } => {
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
            ExprKind::Fixed(items) => Make::Fixed(self.values(items)),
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
                let mut body = self.block(|writer| {
                    writer.lines(&one.body);
                    one.value.iter().for_each(|value| writer.gives(value));
                });
                self.loops = loops;
                if let Some(var) = one.forwarded {
                    rename(&mut body, var, captures[0]);
                }

                Make::Closure {
                    once: false,
                    yields: one.yields,
                    params: one.params.clone(),
                    captures,
                    body,
                    gives: one.gives.clone(),
                }
            }
            _ => return None,
        })
    }

    /// The implicit arguments of a context manager that observes the way out.
    fn exit_arguments(&mut self, name: String, slots: &mut Vec<Slot>) -> String {
        if name != ON_EXIT {
            return name;
        }
        slots.push(self.make(Make::Failed, Type::Bool));
        slots.push(self.make(Make::Exception, Type::exception().or_none()));
        "__exit__".to_owned()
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
