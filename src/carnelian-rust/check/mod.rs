//! Tree to program, and every rule on the way.

mod checker;
mod declarations;
mod nearest;
mod statements;
mod values;

pub use declarations::check;

#[cfg(test)]
mod tests;
