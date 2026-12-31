//! A block prepares all calls before starting any of them, then publishes all their results.

use crate::program::{Comprehension, Stmt};
use crate::steps::closures::rename;
use crate::steps::writer::Writer;
use crate::steps::{Does, Line, Make, Slot, Step};
use crate::types::builtins::Method;
use crate::types::Type;

impl Writer {
    /// Materializes the accepted bindings, then computes one result for each admitted item.
    pub fn batch(&mut self, made: &Comprehension, ty: &Type) -> Slot {
        let mut items = Vec::new();
        let mut clause = Some(&made.each);
        while let Some(each) = clause {
            items.extend(each.items.iter().copied());
            clause = each.next.as_deref();
        }

        let types: Vec<_> = items.iter().map(|&i| self.slots[i].ty.clone()).collect();
        let row = match types.as_slice() {
            [one] => one.clone(),
            _ => Type::Tuple(types.clone()),
        };
        let input = self.own_slot(Type::List(Box::new(row.clone())));
        self.push(Step::Make { into: input, what: Make::List(vec![]) });

        let add = Does::Part(Method::Append);
        self.each(&made.each, &mut |writer, _| {
            let row = match items.as_slice() {
                [one] => *one,
                _ => writer.make(Make::Tuple(items.clone()), row.clone()),
            };
            writer.push(Step::Call { into: None, does: add.clone(), args: vec![input, row] });
        });

        let into = self.slot(ty.clone());
        let mut work = self.block(|writer| {
            let item = writer.value(&made.element);
            writer.push(Step::Call { into: None, does: add, args: vec![into, item] });
        });

        let params = items
            .into_iter()
            .zip(types)
            .map(|(old, ty)| {
                let new = self.slot(ty);
                self.slots[new].name = self.slots[old].name.clone();
                rename(&mut work, old, new);
                new
            })
            .collect();

        let waits = made.element.waits();
        self.push(Step::Batch { input, params, work, into, waits });
        into
    }

    /// A job may give its result directly to a new variable of the same representation.
    fn result_name(&mut self, call: &mut Line, after: &mut Vec<Line>) {
        if call.step.waits() {
            return;
        }
        let into = match &mut call.step {
            Step::Call { into: Some(slot), .. } | Step::Try { into: Some(slot), .. } => slot,
            _ => return,
        };

        let Some(Line { step: Step::Name { into: dest, place }, .. }) = after.first() else {
            return;
        };
        let value = &self.slots[*into];
        if place.root != *into || value.is_own || value.lent_by.is_some() {
            return;
        }

        if !place.path.is_empty() && matches!(value.ty, Type::Tuple(_)) {
            let first = after.iter().find_map(|line| match &line.step {
                Step::Name { into, .. } => self.slots[*into].name.as_ref(),
                _ => None,
            });
            self.slots[*into].name = first.map(|first| format!("pair_{first}"));
            return;
        }

        if place.path.is_empty()
            && after.len() == 1
            && self.slots[*dest].ty == value.ty
            && (value.ty.is_plain() || matches!(value.ty, Type::Str | Type::Bytes))
        {
            *into = *dest;
            after.clear();
        }
    }

    /// Independent jobs in source order, with the outer calls separated from their arguments.
    pub fn together(&mut self, lines: &[Stmt]) {
        let mut jobs = Vec::new();
        let mut publish = Vec::new();
        for line in lines {
            let mut parts = self.block(|writer| writer.lines(std::slice::from_ref(line)));
            let Some(at) = parts.iter().rposition(|one| job(&one.step)) else {
                self.misses("this expression in `together`; put it in a function and call it");
                return;
            };

            let mut after = parts.split_off(at + 1);
            let mut call = parts.remove(at);
            self.result_name(&mut call, &mut after);
            publish.extend(after);
            jobs.push(call);
            self.lines.extend(parts);
        }
        self.push(Step::Together(jobs));
        self.lines.extend(publish);
    }
}

/// A call other than a change of ownership or a loan.
fn job(step: &Step) -> bool {
    match step {
        Step::Call { does: Does::Holds | Does::HandsOver | Does::Looks(_), .. } => false,
        Step::Call { .. } | Step::Try { .. } => true,
        _ => false,
    }
}
