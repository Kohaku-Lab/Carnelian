//! The public API of a Rust crate as signatures, for `from rust.<crate> import ...`.
//!
//! The only module that knows the format of rustdoc's JSON.

mod api;
mod json;
mod public;
mod shapes;
mod signatures;
mod types;

pub use api::{Api, Apis, Item, Missing, RustType, Signature};
pub use json::Json;
pub use shapes::Shape;

#[cfg(test)]
mod tests;
