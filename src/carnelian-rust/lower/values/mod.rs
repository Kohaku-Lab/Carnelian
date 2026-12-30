//! Values, and how each is held in Rust.

pub(crate) mod calls;
mod collections;
mod lengths;
mod logic;
mod maybe;
mod open;
mod operators;
mod places;
mod rep;
mod rescue;
mod value;

pub use calls::{kept, Hold};
pub use maybe::{look_inside, or_other};
pub use open::sized;
pub use rep::{text, Lowered, Rep};
