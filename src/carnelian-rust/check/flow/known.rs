//! Names that are not `None` at a line, because the program asked.
//!
//! Only a name can be known. A field may get another value in any call, and a name only on a line that says so.

use crate::check::checker::Checker;
use crate::program::Logic;
use crate::syntax::tree::{Expr, ExprKind};

impl Checker {
    /// Notes what is known where `condition` holds, or where it does not.
    pub fn assume(&mut self, condition: &Expr, holds: bool) {
        match &condition.kind {
            ExprKind::IsNone { of, is_not } if *is_not == holds => self.has_value(of),
            ExprKind::Call { callee, args } if holds && self.checks_type(callee) => {
                if let [value, _] = args.as_slice() {
                    self.has_value(&value.value);
                }
            }
            ExprKind::Name(_) if holds => self.has_value(condition),
            ExprKind::Not(inner) => self.assume(inner, !holds),

            // Both sides are as they are only here: `a and b` holds, or `a or b` does not.
            ExprKind::Logic { op, left, right } if (*op == Logic::And) == holds => {
                self.assume(left, holds);
                self.assume(right, holds);
            }
            _ => {}
        }
    }

    /// Reads something that is only worked out where `condition` holds, or where it does not.
    pub fn supposing<T>(
        &mut self,
        condition: &Expr,
        holds: bool,
        inside: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let before = self.state.known.clone();
        self.assume(condition, holds);

        let made = inside(self);
        self.state.known = before;
        made
    }

    /// Whether a name has a value that is not `None`.
    pub fn is_known(&self, name: &str) -> bool {
        let binding = self.names.get(name);
        binding.is_some_and(|one| self.state.known.contains(&(one.name.clone(), one.site)))
    }

    /// Notes whether the new value of a name is not `None`.
    pub fn gets(&mut self, name: &str, has_value: bool) {
        let Some(binding) = self.names.get(name) else {
            return;
        };

        let key = (binding.name.clone(), binding.site);
        match has_value {
            true => self.state.known.insert(key),
            false => self.state.known.remove(&key),
        };
    }

    /// Notes that a value is not `None`, if it is a name.
    pub fn has_value(&mut self, value: &Expr) {
        if let ExprKind::Name(name) = &value.kind {
            self.gets(name, true);
        }
    }
}
