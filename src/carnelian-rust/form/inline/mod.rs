//! A value that is used once stands right where it is used, if everything still happens in the same order
//! and nothing is borrowed for longer than that allows.
//!
//! - `moving`: which values go where
//! - `fitting`: whether one can stand there
//! - `putting`: how a value gets there
//! - `places`: what the place of a value says about its type
//! - `keeping`: what a line may keep open until it is over
//! - `leftover`: names and copies that nobody needs any more
//! - `naming`: loops that call their items what the program calls them
//! - `values`: what can be seen of a value

mod fitting;
mod keeping;
mod leftover;
mod moving;
mod naming;
mod places;
mod putting;
pub mod values;

pub use keeping::stays_changing;
pub use leftover::leftover;
pub use moving::inline;
pub use naming::naming;
pub use putting::put_in;
pub use values::does::{does, holds, itself, may_stop, only_names, wrapped, Does, When};
pub use values::said::{said_in, said_once};
pub use values::taking::takes_any;
