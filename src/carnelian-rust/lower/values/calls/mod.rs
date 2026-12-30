//! Calls of functions, classes and methods.

mod arguments;
mod builtins;
mod bytes_repr;
mod crates;
mod formats;
mod functions;
mod lent;
mod methods;

pub use bytes_repr::{has_bytes, wrap_held};

pub use functions::in_brackets;
pub use lent::{kept, Hold};
