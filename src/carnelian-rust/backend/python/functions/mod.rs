//! How Python calls a function: what it gives, and what comes back.

mod calling;
mod special;

pub use calling::{around, call, function, given, signature, taken};
