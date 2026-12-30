//! The Rust representation of a type in a given home.

mod abilities;
mod names;
mod types;
mod wrapping;

pub use abilities::{abilities, goes_between_threads, Abilities};
pub use names::{
    case_name, const_name, data_name, field_name, handle_name, method_name, name, variant_name,
};
pub use types::{any_name, argument, class_name, parameter, rust, stored, type_name};
pub use wrapping::{field, share, share_whole, shared, whole};

#[cfg(test)]
mod tests;
