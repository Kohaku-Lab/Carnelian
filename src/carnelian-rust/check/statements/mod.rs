//! The lines of a function.

mod assign;
mod blocks;
mod branches;
mod exits;
mod inference;
mod leaving;
mod loops;
mod places;
mod unpacking;
mod unused;

pub use inference::Empty;
pub use loops::every_value;
