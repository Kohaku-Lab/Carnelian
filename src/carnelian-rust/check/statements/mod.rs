//! The lines of a function.

mod assign;
mod block;
mod branches;
mod inference;
mod leaving;
mod loops;
mod places;
mod together;
mod unpacking;
mod unused;

pub use inference::Empty;
pub use loops::every_value;
