//! Things, and what they are known by.
//!
//! - `places`: names for what is there, and new values for it
//! - `pointers`: variables that several share an object by
//! - `opening`: values that are taken apart
//! - `closures`: functions that are values

mod closures;
mod opening;
mod places;
mod pointers;

pub use pointers::{is_shared, shared};
