//! Declarations: classes, traits and functions, and what the lowering knows while it goes through them.

mod callbacks;
mod classes;
mod contracts;
mod file;
mod functions;
mod known;
mod records;

pub use file::lower;
pub use known::{asked_place, AskedPlace, Lowerer};
