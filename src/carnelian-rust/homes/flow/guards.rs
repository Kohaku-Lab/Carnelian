//! Receiver loans held by a Rust result until its consuming call or its destructor.

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::flow::Flow;
use crate::imports::{Receiver, Shape};
use crate::program::RustCall;
use crate::steps::{Does, Slot, Step};

/// A result that must be released before the owner can be moved or changed.
pub(super) struct Guard {
    result: Slot,
    roots: Vec<Slot>,
    exclusive: bool,
}

impl Flow<'_> {
    /// Whether the call returns a non-copying value that borrows the receiver.
    pub fn is_guard(&self, into: Option<Slot>, call: &RustCall) -> bool {
        let result = into.and_then(|i| self.body.slots[i].ty.foreign());
        call.receiver.is_some()
            && call.borrows.contains(&0)
            && matches!(call.gives, Shape::Type(..))
            && result.is_some_and(|ty| ty.borrows && !ty.is_clone)
    }

    /// A guard is created only on the path where the call succeeds.
    pub fn guard(&mut self, result: Slot, does: &Does, args: &[Slot]) {
        let Does::Crate(call) = does.itself() else { return };
        if !self.is_guard(Some(result), call) {
            return;
        }
        let Some((&of, rest)) = args.split_first() else { return };
        let exclusive = call.receiver == Some(Receiver::Changes);
        let roots = self.of(of).endpoints;

        if exclusive
            && rest.iter().any(|arg| self.of(*arg).endpoints.iter().any(|one| roots.contains(one)))
        {
            let message = "this call needs the receiver alone, but an argument still refers to it";
            let wrong = Diagnostic::new(Kind::Type, self.span, message);
            self.found.push(wrong.or(
                "read what the callback needs before the call",
                "count = query.column_count()",
            ));
        }

        for &arg in rest {
            if matches!(self.body.slots[arg].ty, crate::types::Type::Function(_)) {
                let roots = self.of(arg).endpoints;
                if !roots.is_empty() {
                    self.guards.push(Guard { result, roots, exclusive: false });
                }
            }
        }

        if let Some(state) = &mut self.state {
            state[result].outstanding = true;
            self.guards.push(Guard { result, roots, exclusive });
        }
    }

    /// Refuses reads during an exclusive loan and transfers during either kind of loan.
    pub(super) fn check_guards(&mut self, slot: Slot, step: &Step) {
        let Some(state) = &self.state else { return };
        if self.guards.is_empty() || state[slot].endpoints.is_empty() {
            return;
        }
        let exclusive = match step {
            Step::Call { does: Does::HandsOver | Does::Looks(true), .. } => true,
            Step::Call { does: Does::Crate(call), args, .. }
            | Step::Try { does: Does::Crate(call), args, .. } => {
                args.first() == Some(&slot)
                    && call.receiver == Some(Receiver::Changes)
                    && self.body.slots[slot].ty.foreign().is_some_and(|one| one.borrows)
            }
            _ => false,
        };

        let conflicts = |guard: &&Guard| {
            (exclusive || guard.exclusive)
                && state[guard.result].outstanding
                && guard.roots.iter().any(|i| state[slot].endpoints.contains(i))
        };
        let Some(one) = self.guards.iter().rev().find(conflicts) else { return };

        let slots = &self.body.slots;
        let name = |i: Slot| slots[i].name.clone().unwrap_or_else(|| slots[i].ty.to_string());
        let holder = state
            .iter()
            .enumerate()
            .find(|(i, owned)| slots[*i].name.is_some() && owned.endpoints.contains(&one.result));
        let who = name(holder.map_or(one.result, |(i, _)| i));
        let message = format!("`{who}` still borrows `{}`", name(slot));
        let wrong = Diagnostic::new(Kind::Type, self.span, message);
        self.found.push(wrong.or("finish using it first", format!("drop({who})")));
    }
}
