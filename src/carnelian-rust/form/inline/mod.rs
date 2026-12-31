//! A value that is used once stands right where it is used, if everything still happens in the same order
//! and nothing is borrowed for longer than that allows.
//!
//! - `moving`: which values go where
//! - `finding`: where a name stands in a value, and what comes before it
//! - `keeping`: what a line may keep open until it is over
//! - `leftover`: names and copies that nobody needs any more
//! - `naming`: loops that call their items what the program calls them
//! - `does`: what a value does while it is worked out
//! - `said`: how often each name is said

mod does;
pub mod finding;
mod keeping;
mod leftover;
mod moving;
mod naming;
mod said;

pub use does::{does, holds, itself, may_stop, only_names, takes_any, Does};
pub use keeping::stays_changing;
pub use leftover::leftover;
pub use moving::{inline, put_in};
pub use naming::naming;
pub use said::{said_in, said_once};
