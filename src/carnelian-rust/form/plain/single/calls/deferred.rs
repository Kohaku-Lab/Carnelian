//! Values ready before a future is returned to a Rust consumer.

use crate::form::plain::Plain;
use crate::form::rust::{Expr, StmtKind};
use crate::steps::Slot;
use crate::types::Type;

impl Plain<'_> {
    /// A future owning temporary arguments and holding references to longer-lived inputs.
    pub(super) fn deferred(&mut self, mut call: Expr, slots: &[Slot]) -> Expr {
        let Expr::Call { args, .. } = &mut call else {
            return self.no_rust("a deferred call without a function");
        };
        let mut before = Vec::new();
        for (arg, &slot) in args.iter_mut().zip(slots) {
            let name = self.names.fresh("input");
            let mut value = std::mem::replace(arg, Expr::Name(name.clone()));
            if matches!(self.body.slots[slot].ty, Type::Str | Type::Bytes) {
                value = value.method("to_owned", vec![]);
                *arg = Expr::name(&name).borrow();
            }

            let kind = StmtKind::Let { mutable: false, name, ty: None, value: Some(value) };
            before.push(self.at_hand(kind));
        }
        let body =
            Expr::Written(vec![Ok("async move { ".into()), Err(call.awaited()), Ok(" }".into())]);
        Expr::block(before, body)
    }
}
