//! What values can do by such methods, or by what they are made of.
//!
//! - `types`: which types can be compared and ordered
//! - `keys`: which classes can be a key
//! - `asks`: which classes a program asks for it, for the sake of those below them

mod asks;
mod keys;
mod types;

pub use keys::says_a_number;
