//! What stands at the left edge of a file.

mod classes;
mod docs;
mod enums;
mod functions;
mod imports;
mod module;
mod types;

pub use module::{imports, parse};
