//! Concrete types supplied by Rust defaults and trait implementations.

mod conditions;
mod implementations;
mod projections;
mod slots;

pub(super) use conditions::{arithmetic, ordinary_trait, read_impl};
pub(super) use implementations::subject;
pub(super) use projections::{definitions, prepare};
pub(super) use slots::{alias_prefix, check_tail};
