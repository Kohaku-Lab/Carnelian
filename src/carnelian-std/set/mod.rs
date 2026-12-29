//! A set: what is there or not, in the order in which it came.

mod members;
mod together;
mod traits;

pub use members::{IntoMembers, Members, Set};

#[cfg(test)]
mod tests;
