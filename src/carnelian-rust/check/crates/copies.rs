//! Values of crates that nobody can copy.

use crate::check::checker::Checker;
use crate::program::{Expr, ExprKind, RustCall};
use crate::types::Type;

impl Checker {
    /// A value that has no copy is gone after the call that takes it.
    pub fn hands_on(&mut self, value: &Expr, end: usize) {
        if let Some(name) = self.never_copied(&value.ty) {
            self.require_transfer(value, end, &name);
        }
    }

    /// Checks the concrete arguments and receiver whose data leave their handles.
    pub(super) fn check_transfers(&mut self, call: &RustCall, end: usize) {
        for (at, input) in call.of.iter().chain(&call.args).enumerate() {
            if !call.consumes_object(at, input) {
                continue;
            }
            let mut value = input;
            while let ExprKind::Give(inner) | ExprKind::Own(inner) | ExprKind::Some(inner) =
                &value.kind
            {
                value = inner;
            }
            if value.is_place() {
                self.require_transfer(value, end, &value.ty.to_string());
            }
        }
    }

    /// The name of a type whose values nobody can copy, or nothing for others.
    pub fn never_copied(&self, ty: &Type) -> Option<String> {
        match ty.bare() {
            Type::Rust(one) if !one.is_clone => Some(one.name().to_owned()),
            Type::Param(one) if one.can.stays => Some(one.name.clone()),
            _ => None,
        }
    }
}
