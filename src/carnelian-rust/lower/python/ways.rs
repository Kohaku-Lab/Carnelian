//! How Python gives an argument.

use crate::lower::forms::Way;
use crate::program::{by_steps, Mode, Param};
use crate::types::Type;

/// How Python gives an argument.
pub fn way(param: &Param) -> Way {
    if by_steps()
        && matches!(param.ty, Type::Class(..) | Type::Maybe(_) | Type::Enum(_))
        && !param.ty.is_plain()
    {
        return Way::Look;
    }
    match (param.mode, &param.ty) {
        (Mode::Read, Type::Str) => Way::Text,
        (Mode::Read, Type::Maybe(inner)) if !inner.is_plain() => Way::Maybe,
        (Mode::Read, Type::Class(..)) => Way::Object,
        (Mode::Read, Type::Enum(_)) if !param.ty.is_plain() => Way::Object,
        (Mode::Read, ty) if !ty.is_plain() => Way::Look,

        (Mode::Mutable, Type::List(_)) => Way::ChangedList,
        (Mode::Mutable, Type::Dict(..)) => Way::ChangedDict,
        (Mode::Mutable, Type::Set(_)) => Way::ChangedSet,
        (Mode::Mutable, _) => Way::ChangedObject,
        _ => Way::Value,
    }
}
