//! Tree to program, and every rule on the way.

mod cases;
mod checker;
mod crates;
mod declarations;
mod failing;
mod flow;
mod near;
mod nearest;
mod sharing;
mod statements;
mod values;

pub use declarations::check;
pub use near::{moved, near_path, Exports, Near};

#[cfg(test)]
mod tests;
