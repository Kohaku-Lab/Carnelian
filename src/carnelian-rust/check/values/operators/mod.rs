//! Numeric and user-defined operators.

mod binary;
mod storage;
mod unary;

pub(super) use storage::{at_width, pair_width, write_number};
