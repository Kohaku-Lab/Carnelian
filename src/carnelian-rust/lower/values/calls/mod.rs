//! Calls of functions, classes and methods.

mod arguments;
mod best;
mod builtins;
mod bytes_repr;
mod crates;
mod formats;
mod functions;
mod lent;
mod methods;

pub use bytes_repr::{has_bytes, wrap_bytes};

pub use lent::{kept, Hold};
