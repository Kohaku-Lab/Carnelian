//! How Python calls a function: what it gives, and what comes back.

mod arguments;
mod calling;
mod constructor;
mod detached;
mod identity;
mod params;
mod special;

pub use calling::{free, function};
pub use constructor::made;
pub use identity::{fields, many, needed, property, route};
pub use params::{given, signature};
