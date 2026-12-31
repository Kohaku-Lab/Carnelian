//! How the steps of a program look in Rust: a plain way for every step, and nicer ones that may take
//! its place where the steps show that nothing else comes of it.

mod cases;
pub mod declarations;
mod detached;
mod fixed;
mod handlers;
mod inline;
mod labels;
mod last;
mod loops;
mod nicer;
pub mod plain;
mod questions;
pub mod rust;
mod tidy;
mod updates;
mod whole;
pub mod words;

pub use whole::{module, module_with_defaults};
