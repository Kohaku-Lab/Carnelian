//! Things, and what they are known by.
//!
//! - `places`: names for what is there, and new values for it
//! - `pointers`: variables that several share an object by
//! - `opening`: values that are taken apart
//! - `closures`: functions that are values

mod closures;
mod handing;
mod opening;
mod places;
mod pointers;
mod questions;

pub use pointers::{is_pointed, is_shared, shared, shared_as};
