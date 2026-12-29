//! Running a program that has no Cargo project around it.

mod library;
mod program;
mod project;
mod together;

pub use program::{start, NoStart};
pub(crate) use together::Shared;
