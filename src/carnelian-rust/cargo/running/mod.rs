//! Running a program that has no Cargo project around it, or importing it into Python.

mod causes;
mod extension;
mod library;
mod linked;
mod owners;
mod program;
mod project;
mod together;

pub use extension::{extension, Extension};
pub use program::{start, NoStart};
pub use project::Makes;
pub(crate) use together::Shared;
