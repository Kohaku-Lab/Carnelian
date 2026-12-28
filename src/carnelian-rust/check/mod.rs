//! Tree to program, and every rule on the way.

mod checker;
mod crates;
mod declarations;
mod flow;
mod nearest;
mod sharing;
mod statements;
mod values;

pub use declarations::check;

#[cfg(test)]
mod tests;
