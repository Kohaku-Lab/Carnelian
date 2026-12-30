//! A value that is used once stands right where it is used, if everything still happens in the same order
//! and nothing is borrowed for longer than that allows.
//!
//! - `moving`: which values go where
//! - `leftover`: names and copies that nobody needs any more
//! - `naming`: loops that call their items what the program calls them
//! - `does`: what a value does while it is worked out
//! - `said`: how often each name is said

mod does;
mod leftover;
mod moving;
mod naming;
mod said;

pub use does::{holds, only_names, takes_any};
pub use leftover::leftover;
pub use moving::{inline, put_in};
pub use naming::naming;
pub use said::said_in;
