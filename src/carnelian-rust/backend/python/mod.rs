//! The PyO3 binding of what an `export` line shows to Python, and its `.pyi` stub.
//!
//! `sources/` holds the Rust that every binding needs.

mod binding;
mod classes;
mod enums;
mod errors;
mod functions;
mod stubs;
mod template;

pub use binding::binding;
pub use stubs::{stubs, HEAD};
