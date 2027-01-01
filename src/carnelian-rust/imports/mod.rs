//! The public API of a Rust crate as signatures, for `from rust.<crate> import ...`.
//!
//! `rustdoc` is the only module that knows the format of rustdoc's JSON. What Rust brings along was read
//! once, and `summary` keeps it.

mod api;
mod json;
mod rustdoc;
mod shapes;
mod summary;

pub use api::{
    Api, Apis, Callable, Data, Equality, Impl, Item, Missing, Open, Receiver, RustTrait, RustType,
    Signature, IGNORED_ERROR, PANIC_ERROR, STANDARD, UNIT_ERROR,
};
pub use json::Json;
pub use rustdoc::{BYTE_LIKE, PATH_LIKE, STAND_IN};
pub use shapes::{Bounds, CallKind, Closure, Shape};
pub use summary::{primitive, PointerBytes, Primitive};

#[cfg(test)]
mod tests;
