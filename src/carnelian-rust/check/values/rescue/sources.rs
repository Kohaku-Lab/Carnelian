//! The error handler surrounding an entire walk, including all the sources of a zip.

use super::Frame;
use crate::check::checker::Checker;
use crate::check::values::collections::Part;
use crate::diagnostics::Kind;
use crate::program::{Exit, Failing, Rescue, Source};
use crate::syntax::{tree, write_value};
use crate::types::builtins::Function;

impl Checker {
    /// The outer iterator of a generator expression is advanced only after construction.
    pub fn iteration_errors(&mut self, source: &tree::Expr, raises: &[String]) -> Option<Failing> {
        raises.first()?;
        if self.acquiring {
            return Some(Failing {
                errors: raises.to_vec(),
                how: Rescue::Pass,
                exit: Exit::Caller,
            });
        }

        if !self.rescues.is_empty() {
            let of = self.broken_at(source.span);
            return self.failures(&of, raises, &write_value(source));
        }
        self.item_errors(source, raises)
    }

    /// Where a failure of the expression or of any of its items goes.
    pub(super) fn rescue_action(&mut self, how: &tree::Rescue) -> (Rescue, Exit) {
        match how {
            tree::Rescue::Fallback(_) => {
                (Rescue::Pass, Exit::Try(self.start_try(vec![], true, true, false)))
            }
            tree::Rescue::Pass => (Rescue::Pass, Exit::Caller),
            tree::Rescue::Other(error) => {
                let (error, exit) = self.other_error(error);
                (Rescue::Other(Box::new(error)), exit)
            }
            tree::Rescue::Stop => (Rescue::Stop, Exit::Caller),
        }
    }

    /// `for ... in zip(...) or raise:` applies to every acquisition, step and close.
    pub fn rescued_source(
        &mut self,
        value: &tree::Expr,
        how: &tree::Rescue,
    ) -> Option<(Source, Part)> {
        if matches!(how, tree::Rescue::Fallback(_)) {
            return None;
        }
        let tree::ExprKind::Call { callee, .. } = &value.kind else { return None };
        let tree::ExprKind::Name(name) = &callee.kind else { return None };
        if !matches!(
            self.builtin_named(name),
            Some(Function::Zip | Function::Enumerate | Function::Map | Function::Filter)
        ) {
            return None;
        }

        let (how, exit) = self.rescue_action(how);
        self.rescues.push(Frame { how, exit, is_used: false });
        let result = self.known_source(value);
        if self.rescues.pop().is_some_and(|frame| !frame.is_used) && result.is_some() {
            self.wrong(Kind::Error, value.span, "nothing here can fail; omit the error handler");
        }
        result
    }
}
