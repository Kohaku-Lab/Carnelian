//! Runs cargo and maturin, and brings their errors back to the line of the `.crn` file.

mod program;
mod project;

pub use program::{start, NoStart};
