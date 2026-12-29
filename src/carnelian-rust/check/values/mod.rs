//! Values: what each is, and whether it fits where it stands.

mod atoms;
mod attributes;
mod calls;
mod collections;
mod formats;
mod functions;
mod logic;
mod operators;
mod rescue;
mod value;

pub use calls::{as_it_is, kept_in, widened, Given};
pub use collections::{common, Items};
pub use functions::opened;
pub use rescue::Frame;
pub use value::fitted;
