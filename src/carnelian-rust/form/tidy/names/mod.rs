//! Names that a person would not write.
//!
//! - `passing`: a name for a while only, and what is opened for a single line
//! - `same`: one name for things that are not there at the same time

mod passing;
mod same;

pub use passing::{names, opens_own};
pub use same::same_names;
