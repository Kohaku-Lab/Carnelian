//! Messages for the Rust logger of a program or for standard error.

mod output;

pub use output::{emit, set_level};
