//! Helpers for the value and container types present in exported signatures.

use crate::backend::python::template::body;
use crate::backend::rust::Rust;
use crate::form::rust::Binding;
use crate::types::Type;

/// Writes only the conversions used by this binding, inside `python::crn`.
pub fn support(out: &mut Rust, one: &Binding) {
    let members = super::unions::support(out, one);
    super::standard::support(out, one, &members);

    let numbered = one.all_functions().any(|one| one.detached == Some(true));
    let arrays = one.all_functions().any(|f| f.buffers.is_some());
    let bigint = one.has(&|ty| *ty == Type::BigInt) || members.contains(&Type::BigInt);

    let more = [
        (include_str!("../sources/containers/arrays.rs"), arrays),
        (include_str!("../sources/containers/returned.rs"), numbered),
        (include_str!("../sources/bigint.rs"), bigint),
        (include_str!("../sources/dicts.rs"), one.has(&|ty| matches!(ty, Type::Dict(..)))),
        (include_str!("../sources/sets.rs"), one.has(&|ty| matches!(ty, Type::Set(_)))),
        (include_str!("../sources/tuples.rs"), one.has(&|ty| matches!(ty, Type::Tuple(_)))),
    ];

    for (source, _) in more.into_iter().filter(|(_, is_needed)| *is_needed) {
        out.line(0, "", None);
        out.line(2, body(source), None);
    }
}
