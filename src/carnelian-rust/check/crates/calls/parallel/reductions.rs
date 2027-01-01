//! Terminal operations of a parallel iterator.

use crate::check::crates::traits::shape_of;
use crate::imports::{Receiver, Shape, Signature};
use crate::types::Type;

/// A result annotation or shareable input for a parallel operation.
pub(super) fn repair(method: &str) -> (&'static str, &'static str) {
    match method {
        "sum" => ("the sum needs a numeric result type", "total: int = mapped.sum()"),
        "collect" => {
            ("collect needs a list of the mapped items", "items: list[str] = mapped.collect()")
        }
        _ => ("these items cannot be shared between threads", "scores = [p.hp for p in players]"),
    }
}

/// A reduction to the requested numeric result or ordered list of owned items.
pub(super) fn reduce(method: &str, item: Shape, wanted: Option<&Type>) -> Option<Signature> {
    let ty = wanted?;
    let gives = shape_of(ty);
    let valid = match (method, ty) {
        ("sum", Type::Int | Type::Float) => item.owned() == gives,
        ("collect", Type::List(element)) => item == shape_of(element),
        _ => false,
    };
    valid.then(|| Signature::direct(Some(Receiver::UsesUp), gives))
}
