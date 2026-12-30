//! Local functions read reassigned names at each call.

use std::collections::BTreeMap;

use crate::program::{Expr, ExprKind, Function, Stmt, StmtKind};
use crate::steps::writer::Writer;
use crate::steps::Slot;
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
            let is_open = !ty.is_plain() && self.slots[slot].given.is_none();
            signature.takes.push(Taken { ty, is_open, is_own: false });
            one.params.push(slot);
        }
        self.slots[var].ty = lifted.ty.clone();
        self.value(&lifted)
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
