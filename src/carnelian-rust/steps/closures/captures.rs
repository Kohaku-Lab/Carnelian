//! Local functions read reassigned names at each call.

use std::collections::BTreeSet;

use crate::program::{Expr, ExprKind, Function, Mode, Stmt, StmtKind};
use crate::steps::closures::rename;
use crate::steps::writer::Writer;
use crate::steps::{Kept, Make, Slot, Step};
use crate::types::{Taken, Type};

/// The variables assigned again, which cannot stand in for an earlier name.
pub fn rebound(function: &Function) -> BTreeSet<Slot> {
    let mut written = BTreeSet::new();
    collect(&function.body, &mut written);
    written
}

/// Assignments in the same slot namespace, including local functions.
fn collect(lines: &[Stmt], written: &mut BTreeSet<Slot>) {
    for line in lines {
        if let StmtKind::Set { var, value, is_first } = &line.kind {
            if !is_first {
                written.insert(*var);
            }
            if let ExprKind::Closure(one) = &value.kind {
                collect(&one.body, written);
            }
        }

        for block in line.blocks() {
            collect(block, written);
        }
    }
}

impl Writer {
    /// Give the local function an extra parameter for each name read at call time.
    pub fn definition(&mut self, var: Slot, value: &Expr) -> Slot {
        let Some(inputs) = self.late.get(&var) else { return self.value(value) };
        let mut lifted = value.clone();
        let (ExprKind::Closure(one), Type::Function(signature)) =
            (&mut lifted.kind, &mut lifted.ty)
        else {
            return self.misses("reassigning a local function with late-bound inputs");
        };
        one.looks.retain(|seen| !seen.root().is_some_and(|id| inputs.contains(&id)));

        for &slot in inputs {
            let ty = self.slots[slot].ty.clone();
            signature.takes.push(Taken { ty, is_open: false, is_own: false, mutable: false });
            one.params.push(slot);
        }
        self.slots[var].ty = lifted.ty.clone();
        let inputs = inputs.clone();
        let made = self.value(&lifted);
        inputs.into_iter().for_each(|slot| self.inner_slot(made, slot));
        made
    }

    /// Lets a function have a slot of its own for an input that is called like a name around it.
    fn inner_slot(&mut self, function: Slot, input: Slot) {
        let inner = self.slots.len();
        let of = self.slots[input].clone();

        // A number is a copy, and what can change is the same object as outside, which the function may change.
        let is_lent = !of.ty.is_plain() && !of.ty.can_change();
        let given = is_lent.then_some(Mode::Read);
        self.slots.push(Kept { given, changes: false, ..of });

        let made = self.lines.iter_mut().rev().find_map(|line| match &mut line.step {
            Step::Make { into, what: Make::Closure { params, body, .. } } if *into == function => {
                Some((params, body))
            }
            _ => None,
        });
        if let Some((params, body)) = made {
            params.iter_mut().filter(|one| **one == input).for_each(|one| *one = inner);
            rename(body, input, inner);
        }
    }

    /// The function, its arguments and the current values of its late-bound names.
    pub fn invoke(&mut self, of: &Expr, args: &[Expr]) -> Vec<Slot> {
        let function = match of.kind {
            ExprKind::Local(var) => var,
            _ => self.value(of),
        };
        let mut slots = vec![function];

        slots.extend(self.values(args));
        if let Some(inputs) = self.late.get(&function) {
            slots.extend(inputs);
        }
        slots
    }
}
