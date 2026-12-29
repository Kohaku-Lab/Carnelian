//! What rustdoc writes about a crate.

mod aliases;
mod associated;
mod data;
mod docs;
mod open;
mod shapes;
mod signatures;
mod types;

pub use docs::{read, shown_whole, STAND_IN};
pub use open::PATH_LIKE;
