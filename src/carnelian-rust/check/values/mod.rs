//! Values: what each is, and whether it fits where it stands.

mod atoms;
mod attributes;
mod calls;
mod collections;
mod differing;
mod fitting;
mod formats;
mod functions;
mod logic;
mod operators;
mod rescue;
mod value;

pub use calls::{as_it_is, kept_in, stored_numbers, unsigned_word, widened, Given};
pub use collections::Items;
pub use fitting::fitted;
pub use functions::{given_in, opened, Recursive};
pub(in crate::check) use operators::stored_type;
pub use rescue::{FirstLine, Frame};
