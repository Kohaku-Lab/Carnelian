//! The files of one project, each as a module of one file of Rust.
//!
//! - `files`: where each of them goes, and what they ask of each other
//! - `families`: which classes are a kind of others, and what the files ask of these
//! - `causes`: which errors stay on one thread, for all of them
//! - `settling`: methods that do more than the one above, which is in another file
//! - `paths`: where one of them is, as another one says it
//! - `owners`: which of them has what all of them need

mod causes;
mod exceptions;
mod families;
mod files;
mod owners;
mod paths;
mod settling;
#[cfg(test)]
mod tests;

pub use files::{together, Shared, Together};
pub use settling::{settle, Checked};
