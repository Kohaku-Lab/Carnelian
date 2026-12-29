//! Names that a file gives to values, to types and to enums.

mod class_consts;
mod consts;
mod decorators;
mod derives;
mod enums;
mod fixed;
mod nature;
mod types;

pub use class_consts::inherit_consts;

pub(super) use decorators::only_wraps;
