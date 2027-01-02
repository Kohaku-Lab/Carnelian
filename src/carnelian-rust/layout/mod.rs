//! The Rust representation of a type in a given home.

mod abilities;
mod constants;
mod family;
mod names;
mod types;
mod wrapping;

pub use crate::types::rust::{
    allow_names, allow_type, copy_name, has_lower_param, has_upper, implementing, is_lower_type,
    snake_name, words,
};
pub use abilities::{abilities, goes_between_threads, Abilities};
pub use constants::{initialization, Initialization};
pub use family::{compared_as, field_path, parts_above};
/// The trait of whatever leads to a thing that stands right inside of another one.
pub const PARTS: &str = "carnelian_std::own::At";

pub use names::{
    anywhere, by_object, case_name, const_name, data_name, data_of, exact_name, field_name,
    function_path, handle_name, kind_name, method_name, module_name, name, owner_name,
    parse_error_of, variant_name,
};
pub use types::{
    argument, cells, class_name, data, parameter, rust, stored, thread_callback, type_name,
};
pub use wrapping::{boxed, field, share, share_whole, shared, whole};

#[cfg(test)]
mod tests;
