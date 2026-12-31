//! Classes that others are a kind of, by the macros of the library.
//!
//! - `open`: the handle that may lead to any kind of a class
//! - `member`: how a class is a kind of those above it
//! - `methods`: what these list

mod member;
mod methods;
mod open;

pub use member::member;
pub use open::open;
