//! Running a program that has no Cargo project around it, or importing it into Python.

mod extension;
mod library;
mod linked;
mod program;
mod project;
mod python;
mod together;

pub use extension::{extension, specialization, Extension};
pub(crate) use program::executable;
pub use program::{start, NoStart};
pub use project::Makes;
pub(crate) use together::{settle, Checked, Shared};
