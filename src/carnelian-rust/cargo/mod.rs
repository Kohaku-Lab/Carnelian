//! Runs cargo, and brings the errors of rustc back to the line of the `.crn` file.

mod build;
mod command;
mod crates;
mod eject;
mod files;
mod library;
mod messages;
mod near;
mod running;
mod stand_ins;
#[cfg(test)]
mod tests;

pub use build::build;
pub use command::cargo;
pub use crates::Crates;
pub use eject::eject;
pub(crate) use files::formatted;
pub(crate) use near::path_from;
pub use near::{Found, Offered};
pub(crate) use running::{executable, settle, Checked, Shared};
pub use running::{extension, specialization, start, Extension, Makes, NoStart};
