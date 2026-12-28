//! The PyO3 binding of what is marked `@python`, and its `.pyi` stub.
//!
//! `sources/` holds the Rust that every binding needs.

mod binding;
mod classes;
mod errors;
mod functions;
mod stubs;

pub use binding::binding;
pub use stubs::{stubs, HEAD};
