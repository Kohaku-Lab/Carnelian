//! Messages for the Rust logger of a program or for standard error.

mod output;
mod record;
mod timestamp;

pub use output::{emit, format_record, is_enabled, level, set_level};

#[cfg(test)]
mod tests;
