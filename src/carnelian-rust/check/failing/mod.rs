//! `try`: which errors come to it, and what is known where they do.

mod exits;
mod given;
mod handling;
mod trying;

pub use exits::Catching;
pub use handling::Caught;
pub use trying::Written;
