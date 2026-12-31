//! Names that a person would not write.
//!
//! - `passing`: a name for a while only, and what is opened for a single line
//! - `called`: names for values that the program gives none
//! - `same`: one name for things that are not there at the same time
//! - `binding`: every name that a function gives, with the lines that can say it

mod binding;
mod called;
mod passing;
mod same;

pub use called::called;
pub use passing::{names, opens_own};
pub use same::same_names;
