//! The wrappers around a value and its fields.

use crate::layout::types::stored;
use crate::program::Param;
use crate::types::Type;

/// The pointer shared by the names of a mutable object.
pub fn shared(inside: &str) -> String {
    format!("std::rc::Rc<std::cell::RefCell<{inside}>>")
}

/// The expression that puts an object behind a new shared pointer.
pub fn share(value: &str) -> String {
    format!("std::rc::Rc::new(std::cell::RefCell::new({value}))")
}

/// A shared collection that can have names for the places inside it.
pub(super) fn collection(ty: &Type, inside: &str) -> String {
    if ty.has_own_parts() {
        format!("std::rc::Rc<carnelian_std::own::Root<{inside}>>")
    } else {
        shared(inside)
    }
}

/// The type of a field, with a box inside the optional where it breaks a cycle.
pub fn field(one: &Param) -> String {
    if one.boxed {
        if let Type::Maybe(inner) = &one.ty {
            return format!("Option<Box<{}>>", stored(inner));
        }
    }
    stored(&one.ty)
}
