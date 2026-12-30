//! Assigning a value to one place or unpacking it into several.

mod places;
mod unpack;

pub use places::{computes, has_exit, in_tuple, join_parts, parts, unbox_option};
