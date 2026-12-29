//! Declarations: classes, traits and functions, and what the lowering knows while it goes through them.

mod classes;
mod contracts;
mod file;
mod functions;
mod known;

pub use classes::can;
pub use file::lower;
pub use known::Lowerer;
