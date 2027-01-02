//! Tree to program, and every rule on the way.

mod cases;
mod changing;
mod checker;
mod crates;
mod declarations;
mod failing;
mod flow;
mod near;
mod nearest;
mod noting;
mod special;
mod statements;
mod values;
mod views;

pub use declarations::{check, check_target};
pub use declarations::{methods_name, INIT};
pub use failing::original_error;
pub use near::{moved, moved_type, near_path, Exports, Near};
pub(crate) use nearest::distance;
pub(crate) use noting::capture_error;
pub use special::rust_name;

#[cfg(test)]
mod tests;
