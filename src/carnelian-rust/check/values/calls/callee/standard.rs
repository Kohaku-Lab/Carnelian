//! Standard library calls whose input selects a concrete signature.

use crate::check::checker::{Checker, Head};
use crate::program::Expr;
use crate::syntax::tree::{Arg, ExprKind};
use crate::types::Type;

/// The counter declaration, independent of the spelling at the import site.
const COUNTER: &str = "__crn_std::collections::Counter";

impl Checker {
    /// A shared iterator is advanced, unlike a list that is only read.
    pub fn sequence_call(&mut self, name: String, args: &[Arg]) -> (String, Option<Box<Expr>>) {
        let alternative = match name.as_str() {
            "__crn_std::seq::takewhile" => "__crn_std::seq::_takewhile",
            "__crn_std::seq::dropwhile" => "__crn_std::seq::_dropwhile",
            "__crn_std::seq::reduce" => "__crn_std::seq::_reduce",
            _ => return (name, None),
        };

        let named = args.iter().find(|a| a.name.as_ref().is_some_and(|n| n.text == "items"));
        let Some(arg) = named.or_else(|| args.get(1)) else { return (name, None) };
        if matches!(arg.value.kind, ExprKind::List(_)) {
            return (name, None);
        }

        let items = self.value(&arg.value);
        let name =
            if matches!(items.ty, Type::Iterator(_)) { alternative.to_owned() } else { name };
        (name, Some(Box::new(items)))
    }

    /// Only a mapping supplies counts. A list of pairs still counts each pair as a key.
    pub fn counter_input(
        &mut self,
        receiver: &Type,
        method: &str,
        args: &[Arg],
    ) -> Option<(&'static str, Head, Option<Box<Expr>>)> {
        let [arg] = args else { return None };
        if receiver.key() != Some(COUNTER) || method != "update" {
            return None;
        }

        let (name, input) = match arg.value.kind {
            ExprKind::List(_) => return None,
            ExprKind::Dict(_) => ("_update_counts", None),
            _ => {
                let items = self.value(&arg.value);

                let name = match &items.ty {
                    Type::Dict(..) => "_update_counts",
                    ty if ty.key() == Some(COUNTER) => "_update_counter",
                    _ => "update",
                };
                (name, Some(Box::new(items)))
            }
        };

        Some((name, self.method_of(receiver, name)?, input))
    }
}
