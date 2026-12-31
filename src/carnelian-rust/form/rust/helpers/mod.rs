//! What the compiler adds to a file.
//!
//! - `helper`: every function and type that it can add
//! - `names`: what they are called in the module `crn`
//! - `needs`: which of them call others

mod helper;
mod names;
mod needs;

pub use helper::Helper;
