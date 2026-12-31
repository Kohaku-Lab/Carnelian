//! What a function in another one sees of it.
//!
//! - `captures`: the names that it reads at each call
//! - `renaming`: slots of its own for those

mod captures;
mod renaming;

pub use captures::{late, rebound};
pub use renaming::rename;
