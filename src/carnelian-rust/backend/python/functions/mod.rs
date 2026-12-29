//! How Python calls a function: what it gives, and what comes back.

mod calling;
mod params;
mod special;

pub use calling::{around, call, function};
pub use params::{given, signature, taken};
