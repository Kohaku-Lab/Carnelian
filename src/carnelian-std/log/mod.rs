//! Messages for the Rust logger of a program or for standard error.

mod output;
mod timestamp;

pub use output::{emit, set_level};

#[cfg(test)]
mod tests;
