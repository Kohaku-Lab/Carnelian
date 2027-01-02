//! Rust identifier rules shared across checking, lowering, and module layout.
//!
//! - `names`: how a name of the program is written in Rust
//! - `words`: the names that a text of Rust says

mod names;
mod words;

#[cfg(test)]
mod tests;

pub use names::{
    allow_names, allow_type, camel_name, choose, copy_name, error_name, has_lower_param, has_upper,
    implementing, is_fixed, is_lower_type, module_item, module_path, reference, rust_ident,
    snake_name, RustKind,
};
pub use words::{bare, is_part, places, words};
