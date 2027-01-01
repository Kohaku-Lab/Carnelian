//! Methods such as `__add__`, which the language calls by itself.

mod abilities;
mod files;
mod making;
mod names;
mod places;
mod uses;

pub use making::example;
pub use names::{rust_name, BOTH};

pub use abilities::{says_a_number, told_apart, Given};
