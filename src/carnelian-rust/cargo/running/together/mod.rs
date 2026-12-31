//! The files of one project, each as a module of one file of Rust.
//!
//! - `files`: where each of them goes, and what they ask of each other
//! - `causes`: which errors stay on one thread, for all of them
//! - `paths`: where one of them is, as another one says it
//! - `owners`: which of them has what all of them need

mod causes;
mod files;
mod owners;
mod paths;
#[cfg(test)]
mod tests;

pub use files::{together, Shared, Together};
