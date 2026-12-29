//! Runs cargo, and brings the errors of rustc back to the line of the `.crn` file.

mod build;
mod command;
mod crates;
mod eject;
mod files;
mod messages;
mod near;
mod program;
mod project;
mod together;

pub use build::build;
pub use command::cargo;
pub use crates::Crates;
pub use eject::eject;
pub use near::{Found, Offered};
pub use program::{start, NoStart};
pub(crate) use together::Shared;
