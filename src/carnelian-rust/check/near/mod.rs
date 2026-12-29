//! Names from other files of the program.

mod blueprint;
mod exports;
mod moving;
mod names;
mod own;
mod private;
mod types;

pub use blueprint::{check_blocked_fields, is_blocked_method, shift_class, Blueprint, BUILTIN};
pub use exports::{Exports, Near};
pub use moving::moved;
pub use names::near_path;
