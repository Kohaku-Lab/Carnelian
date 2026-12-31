//! The Python interface of a checked program, using the same declarations as Rust.

mod declarations;
mod defaults;
mod functions;
mod names;

pub use declarations::{exports, module};
pub use names::outside;
