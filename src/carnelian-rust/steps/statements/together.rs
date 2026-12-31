//! A block prepares all calls before starting any of them, then publishes all their results.

use crate::program::{Comprehension, Stmt};
use crate::steps::closures::rename;
use crate::steps::writer::Writer;
use crate::steps::{Does, Make, Slot, Step};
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
        let tuple = Type::Tuple(types.clone());
        let input = self.make(Make::List(vec![]), Type::List(Box::new(tuple.clone())));
        let add = Does::Part(Method::Append);
        self.each(&made.each, &mut |writer, _| {
            let row = writer.make(Make::Tuple(items.clone()), tuple.clone());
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
                rename(&mut work, old, new);
                new
            })
            .collect();
        let waits = made.element.waits();
        self.push(Step::Batch { input, params, work, into, waits });
        into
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

            publish.extend(parts.drain(at + 1..));
            jobs.push(parts.remove(at));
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
