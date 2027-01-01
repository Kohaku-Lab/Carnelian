//! The checked expression or dictionary view that supplies the items of a loop.

use super::Part;
use crate::check::checker::Checker;
use crate::check::crates::Written;
use crate::program::{Expr, Source};
use crate::syntax::{tree, write_value};
use crate::types::builtins::Method;
use crate::types::Type;

/// A view or a value and whether checking it already gave a diagnostic.
pub(in crate::check::values::collections) enum Input {
    View(Expr, Method),
    Value(Expr, bool),
}

impl Checker {
    /// What a loop or collection constructor reads, including a method with no arguments.
    pub(in crate::check::values::collections) fn iteration_input(
        &mut self,
        source: &tree::Expr,
        wanted: Option<&Type>,
    ) -> Input {
        let preparing = std::mem::take(&mut self.acquiring);
        let found = self.found.len();
        let input = self.member_input(source, wanted, found).unwrap_or_else(|| {
            self.is_source = true;
            let value = self.value_as(source, wanted);
            Input::Value(value, self.found.len() > found)
        });
        self.acquiring = preparing;
        input
    }

    /// A view is selected by the receiver's type at this call, just like any other method.
    fn member_input(
        &mut self,
        call: &tree::Expr,
        wanted: Option<&Type>,
        found: usize,
    ) -> Option<Input> {
        let tree::ExprKind::Call { callee, args } = &call.kind else { return None };
        let tree::ExprKind::Attribute { of, name } = &callee.kind else { return None };
        if !args.is_empty() {
            return None;
        }

        let how = Written { args, brackets: None, wanted, call };
        let made = if let Some(result) = self.associated_part(of, name, how) {
            result
        } else if let Some(value) = self.checked_receiver_value(of, name, how) {
            if let Some(method) = Method::named(&value.ty, &name.text).filter(|m| m.is_source()) {
                return Some(Input::View(value, method));
            }
            self.method_on(value, write_value(of), name, how)
        } else {
            self.broken()
        };

        let value = self.checked_value(call, made, wanted, true);
        Some(Input::Value(value, self.found.len() > found))
    }
}

impl Input {
    /// The items of a checked value or an explicit dictionary view.
    pub(in crate::check::values::collections) fn items(
        self,
        checker: &mut Checker,
        written: &tree::Expr,
        needs: Option<&str>,
    ) -> (Source, Part) {
        self.fitted(checker, written, needs, None)
    }

    /// Resolve views and ordinary sources from checked types, including a target list type.
    pub(in crate::check::values::collections) fn fitted(
        self,
        checker: &mut Checker,
        written: &tree::Expr,
        needs: Option<&str>,
        wanted: Option<&Type>,
    ) -> (Source, Part) {
        let (of, method) = match self {
            Input::Value(of, wrong) => {
                return checker.source_value(written, of, wrong, needs, wanted)
            }
            Input::View(of, method) => (of, method),
        };

        let Type::Dict(key, value) = &of.ty else { unreachable!() };
        let key = || Part::key((**key).clone(), &of);
        let item = || Part::of((**value).clone(), &of);
        let (part, make): (_, fn(Expr) -> Source) = match method {
            Method::Keys => (key(), Source::Keys),
            Method::Values => (item(), Source::Values),
            Method::Items => (Part::Several(vec![key(), item()]), Source::Items),
            _ => unreachable!(),
        };
        (make(of), part)
    }
}
