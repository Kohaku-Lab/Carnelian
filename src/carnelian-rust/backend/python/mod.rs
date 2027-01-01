//! The PyO3 binding of what an `export` line shows to Python, and its `.pyi` stub.
//!
//! `sources/` holds the Rust that every binding needs.

mod binding;
mod classes;
mod conversions;
mod depth;
mod enums;
mod errors;
mod exports;
mod functions;
mod handed;
mod pickling;
mod stubs;
mod template;

pub use binding::binding;
pub use exports::{exports, module};
pub use stubs::{stubs, HEAD};
