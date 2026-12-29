//! Methods such as `__add__`, which the language calls by itself.

mod abilities;
mod files;
mod keys;
mod making;
mod names;
mod places;
mod uses;

pub use names::{rust_name, BOTH};

pub use keys::says_a_number;
