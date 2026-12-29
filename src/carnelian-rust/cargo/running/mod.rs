//! Running a program that has no Cargo project around it, or importing it into Python.

mod extension;
mod library;
mod linked;
mod program;
mod project;
mod together;
mod unions;

pub use extension::{extension, Extension};
pub use program::{start, NoStart};
pub(crate) use together::Shared;
