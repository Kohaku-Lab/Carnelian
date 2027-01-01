//! Local functions read reassigned names at each call.

use std::collections::{BTreeMap, BTreeSet};

use crate::program::{Expr, ExprKind, Function, Mode, Stmt, StmtKind};
use crate::steps::closures::rename;
use crate::steps::writer::Writer;
use crate::steps::{Kept, Make, Slot, Step};
use crate::types::{Taken, Type};

/// The captures that are inputs of each call, rather than part of the function value.
pub fn late(function: &Function) -> BTreeMap<Slot, Vec<Slot>> {
    let mut written = BTreeMap::new();
    let mut definitions = Vec::new();
    collect(&function.body, &mut written, &mut definitions);

    let inputs = definitions.into_iter().filter_map(|(var, at, captures)| {
        if function.vars[var].stored {
            return None;
        }
        let slots = captures.iter().filter_map(Expr::root);
        let live: Vec<_> =
            slots.filter(|id| written.get(id).is_some_and(|when| *when > at)).collect();
        (!live.is_empty()).then_some((var, live))
    });
    inputs.collect()
}

/// The variables that are something else later on.
pub fn rebound(function: &Function) -> BTreeSet<Slot> {
    let mut written = BTreeMap::new();
    collect(&function.body, &mut written, &mut Vec::new());
    written.into_keys().collect()
}

/// Collect assignments to names and local functions in the same slot namespace.
fn collect<'a>(
    lines: &'a [Stmt],
    written: &mut BTreeMap<Slot, usize>,

    definitions: &mut Vec<(Slot, usize, &'a [Expr])>,
) {
    for line in lines {
        if let StmtKind::Set { var, value, is_first } = &line.kind {
            if !is_first {
                written.insert(*var, line.span.start);
            }
            if let ExprKind::Closure(one) = &value.kind {
                definitions.push((*var, value.span.end, &one.looks));
                collect(&one.body, written, definitions);
            }
        }

        for block in line.blocks() {
            collect(block, written, definitions);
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
