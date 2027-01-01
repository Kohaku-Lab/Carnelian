//! The built-in error families and the alternatives known in a handler.

use crate::types::builtins::PYTHON_ERRORS;
use crate::types::Type;

/// The canonical path shared by all files that can raise any error.
pub const ROOT_ERROR: &str = "crn::Exception";

/// The error classes supplied by the language, including the parent of all errors.
pub fn families() -> impl Iterator<Item = &'static str> {
    std::iter::once("Exception").chain(PYTHON_ERRORS)
}

/// The built-in family of a resolved name, distinct from a user class of the same spelling.
pub fn family(path: &str) -> Option<&'static str> {
    let name = path.strip_prefix("crn::")?;
    families().find(|one| *one == name)
}

impl Type {
    /// The built-in error family and the alternatives known at the current handler.
    pub fn error_family(&self) -> Option<(&str, &[Type])> {
        let Type::Class(name, members) = self else { return None };
        family(name).map(|family| (family, members.as_slice()))
    }

    /// A finite set of possible errors for a typed handler, if known.
    pub fn alternatives(&self) -> Option<&[Type]> {
        let (_, members) = self.error_family()?;
        (!members.is_empty()).then_some(members)
    }
}
