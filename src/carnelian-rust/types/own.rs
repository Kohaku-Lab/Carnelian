//! What stands right inside of something else, or is handed over, without a pointer to it.

use crate::syntax::tree::Mode;
use crate::types::Type;

impl Type {
    /// Extension methods on a crate's type borrow the object itself as `self`.
    pub fn views_self(&self) -> bool {
        matches!(self, Type::Rust(_))
    }

    /// The type of something here, once a name stands for it.
    pub fn held(&self) -> &Type {
        match self {
            Type::Own(inner) => inner,
            ty => ty,
        }
    }

    /// Whether something stands right inside of it, without a pointer.
    pub fn has_own_parts(&self) -> bool {
        match self {
            Type::List(item) | Type::Dict(_, item) => matches!(**item, Type::Own(_)),
            _ => false,
        }
    }

    /// The type of an `own` result here, once its parts are behind pointers as everything is.
    pub fn settled(&self) -> Type {
        match self {
            Type::Tuple(parts) => {
                Type::Tuple(parts.iter().map(|part| part.held().clone()).collect())
            }
            ty => ty.held().clone(),
        }
    }

    /// Whether a `view` of it has names for what is inside: an object, or a list that is lent to be changed
    /// and has its things itself.
    pub fn is_lent_as_place(&self, mode: Mode) -> bool {
        matches!(self, Type::Class(name, _) if !crate::types::is_of_project(name))
            || mode == Mode::Mutable && self.has_own_parts()
    }

    /// Whether `own` hands over the thing itself, where others share a pointer to it or only look at it.
    pub fn can_be_own(&self) -> bool {
        let is_held = matches!(self, Type::List(_) | Type::Dict(..) | Type::Set(_) | Type::Rust(_));
        let is_object = matches!(self, Type::Class(name, _) if !name.is_error);
        let buffer = matches!(self.bare(), Type::Str) || matches!(self, Type::Bytes);
        !self.is_plain() && (is_held || is_object || buffer)
    }
}
