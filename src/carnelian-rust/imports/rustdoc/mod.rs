//! What rustdoc writes about a crate.

mod aliases;
mod associated;
mod data;
mod defaults;
mod docs;
mod open;
mod shapes;
mod signatures;
mod types;

pub use docs::{re_exports, read, STAND_IN};
pub use open::{BYTE_LIKE, PATH_LIKE};
