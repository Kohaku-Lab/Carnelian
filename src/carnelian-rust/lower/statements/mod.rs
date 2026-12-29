//! The lines of a function.

mod asked;
mod assign;
mod block;
mod cases;
mod flow;
mod leaving;
mod looking;
mod renewed;

pub use assign::{in_tuple, parts};
pub use block::{apart, end_without_return};
