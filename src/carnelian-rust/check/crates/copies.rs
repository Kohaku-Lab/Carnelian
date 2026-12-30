//! Values of crates that nobody can copy.

use crate::check::checker::Checker;
use crate::types::Type;

impl Checker {
    /// The name of a type whose values nobody can copy, or nothing for others.
    pub fn never_copied(&self, ty: &Type) -> Option<String> {
        match ty.bare() {
            Type::Rust(one) if !one.is_clone => Some(one.name().to_owned()),
            Type::Param(one) if one.can.stays => Some(one.name.clone()),
            _ => None,
        }
    }
}
