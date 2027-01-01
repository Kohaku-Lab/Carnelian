//! Values ready before a future is returned to a Rust consumer.

use crate::form::plain::Plain;
use crate::form::rust::{Expr, StmtKind};
use crate::steps::Slot;
use crate::types::Type;

impl Plain<'_> {
    /// A future owning temporary arguments and holding references to longer-lived inputs.
    pub(super) fn deferred(
        &mut self,
        mut call: Expr,
        slots: &[Slot],
        held: &[(usize, bool)],
        returned: &[usize],
    ) -> Expr {
        let Expr::Call { args, .. } = &mut call else {
            return self.no_rust("a deferred call without a function");
        };
        let mut before = Vec::new();
        let mut owners = Vec::new();
        for (at, (arg, &slot)) in args.iter_mut().zip(slots).enumerate() {
            let name = self.names.fresh("input");
            let mut value = std::mem::replace(arg, Expr::Name(name.clone()));
            if matches!(self.body.slots[slot].ty, Type::Str | Type::Bytes) {
                value = value.method("to_owned", vec![]);
                *arg = Expr::name(&name).borrow();
            }

            let mutable = held.contains(&(at, true));
            if mutable {
                *arg = Expr::BorrowMut(Box::new(Expr::name(&name)));
            } else if held.contains(&(at, false)) {
                *arg = Expr::name(&name).borrow();
            }
            if returned.contains(&at) {
                owners.push(Expr::name(&name));
            }
            let kind = StmtKind::Let { mutable, name, ty: None, value: Some(value) };
            before.push(self.at_hand(kind));
        }

        let mut output = call.awaited();
        if !owners.is_empty() {
            owners.insert(0, output);
            output = Expr::Tuple(owners);
        }
        let body = Expr::Written(vec![Ok("async move { ".into()), Err(output), Ok(" }".into())]);
        Expr::block(before, body)
    }
}
