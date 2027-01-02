//! Numeric and user-defined operators.

mod binary;
mod defaults;
mod storage;
mod unary;

pub(super) use defaults::converted;
pub(in crate::check) use defaults::stored_type;
pub(super) use storage::{at_width, pair_width, write_number};
