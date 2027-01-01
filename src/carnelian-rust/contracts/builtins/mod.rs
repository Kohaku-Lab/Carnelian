//! The operations of the language, a row for each.

mod absent;
mod collections;
mod functions;
mod operators;
mod quiet;
mod texts;

use crate::contracts::contract::Contract;
use crate::types::builtins::Method;
use crate::types::Type;

pub use functions::{big_range, of_function};
pub use operators::of_operator;
pub use quiet::{called, is_quiet};

/// Whether a method of a type of the language changes what it is called on.
pub fn changes(method: Method, of: &Type) -> bool {
    of_method(method, of.bare(), 0).is_some_and(|row| row.changes())
}

/// A method of a type of the language, with so many arguments besides what it belongs to.
pub fn of_method(method: Method, of: &Type, count: usize) -> Option<Contract> {
    match of {
        Type::List(_) if method == Method::Extend && of.has_own_parts() => {
            Some(collections::moves_in())
        }
        Type::List(_) => collections::of_list(method),

        Type::Dict(_, item) if method == Method::Get && matches!(**item, Type::Maybe(_)) => {
            collections::get_maybe(count)
        }
        Type::Dict(..) => collections::of_dict(method, count),
        Type::Set(_) => collections::of_set(method),
        Type::Str => texts::of_text(method, count),
        Type::Bytes => texts::of_bytes(method),
        _ => texts::of_number(method),
    }
}
