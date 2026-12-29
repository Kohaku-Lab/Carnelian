//! Values: what each is, and whether it fits where it stands.

mod atoms;
mod attributes;
mod calls;
mod collections;
mod formats;
mod logic;
mod operators;
mod rescue;
mod value;

pub use calls::{as_it_is, widened};
pub use collections::Items;
pub use rescue::Frame;
pub use value::fitted;
