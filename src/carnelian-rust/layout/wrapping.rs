//! The wrappers around a value and its fields.

use crate::layout::types::stored;
use crate::program::Param;
use crate::types::Type;

/// The pointer shared by the names of a mutable object. `mod crn` of the file says what it is.
pub fn shared(inside: &str) -> String {
    format!("crn::Shared<{inside}>")
}

/// The expression that puts an object behind a new shared pointer.
pub fn share(value: &str) -> String {
    format!("crn::shared({value})")
}

/// The pointer to an object with parts that stand right inside of it.
pub fn whole(inside: &str) -> String {
    format!("crn::own::Shared<{inside}>")
}

/// The expression that puts an object with such parts behind a new pointer.
pub fn share_whole(value: &str) -> String {
    format!("crn::own::shared({value})")
}

/// A shared collection that can have names for the places inside it.
pub(super) fn collection(ty: &Type, inside: &str) -> String {
    if ty.has_own_parts() {
        whole(inside)
    } else {
        shared(inside)
    }
}

/// An enum's payload needs a box when it is another value of the same enum.
pub fn boxed(of: &str, ty: &Type) -> bool {
    ty.key() == Some(of)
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
