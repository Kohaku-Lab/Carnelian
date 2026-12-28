//! Parameters and fields, with their defaults.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Expr, Param};
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// Parameters or fields; `what` is "parameters" or "fields".
    pub fn params(&mut self, written: &[tree::Param], what: &str) -> Vec<Param> {
        let mut names = HashSet::new();
        let mut had_default = false;

        for param in written {
            let (name, span) = (&param.name.text, param.name.span);
            if !names.insert(name) {
                self.wrong(Kind::Name, span, format!("there are two {what} `{name}`"));
            }

            had_default |= param.default.is_some();
            if had_default && param.default.is_none() {
                let message = format!("`{name}` comes after one with a default, and has none");
                self.wrong(Kind::Type, span, message);
            }
        }

        written.iter().map(|one| self.param(one)).collect()
    }

    /// A parameter or a field with its type and its default.
    fn param(&mut self, param: &tree::Param) -> Param {
        let name = param.name.text.clone();
        let ty = self.type_of(&param.ty);
        let default = param.default.as_ref().map(|value| self.default(&name, &ty, value));

        Param { name, ty, default }
    }

    /// The value a parameter has when none is given.
    fn default(&mut self, name: &str, ty: &Type, value: &tree::Expr) -> Expr {
        if !is_written_out(value) {
            let message = "a default is written out, such as `10` or `\"\"`";
            self.wrong(Kind::Type, value.span, message);
            return self.broken_at(value.span);
        }

        self.expected(value, ty, |given| format!("`{name}` is {ty}, and this is {given}"))
    }
}

/// Whether a value stands there as it is, without names and calls.
fn is_written_out(value: &tree::Expr) -> bool {
    match &value.kind {
        tree::ExprKind::Int(_) | tree::ExprKind::Float(_) => true,
        tree::ExprKind::Text(_) | tree::ExprKind::Bool(_) => true,
        tree::ExprKind::Negate(inner) => is_written_out(inner),
        tree::ExprKind::List(items) => items.iter().all(is_written_out),
        _ => false,
    }
}
