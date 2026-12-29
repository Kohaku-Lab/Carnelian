//! What rustdoc writes about a crate.

mod aliases;
mod docs;
mod open;
mod shapes;
mod signatures;
mod types;

pub use docs::{read, shown_whole};
pub use open::PATH_LIKE;
