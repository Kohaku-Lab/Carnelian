//! Names from other files of the program.

mod blueprint;
mod exports;
mod moving;
mod names;
mod own;
mod private;
mod types;

pub use blueprint::{
    bare_builtin, check_blocked_fields, is_blocked_method, renumber_merged, shift_class,
    without_near_paths, Blueprint, BUILTIN,
};
pub use exports::{Exports, Near};
pub use moving::{moved, moved_type};
pub use names::near_path;
pub(crate) use own::type_of as stored_type;
