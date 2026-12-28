//! Runs cargo, and brings the errors of rustc back to the line of the `.crn` file.

mod build;
mod command;
mod crates;
mod files;
mod messages;
mod program;
mod project;

pub use build::build;
pub use command::cargo;
pub use crates::Crates;
pub use program::{start, NoStart};
