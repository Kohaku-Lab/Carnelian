//! The words of an operation's template that depend on the types of its inputs.

mod formats;
mod operations;
mod ordering;
mod records;
mod repr;
mod shown;

pub use ordering::{asks, less, lexicographic};
pub use records::{fields, record, record_bound};
pub use repr::{contains_bytes, repr_of_error};
pub use shown::Words;
