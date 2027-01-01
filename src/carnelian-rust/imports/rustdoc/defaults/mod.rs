//! Concrete types supplied by Rust defaults and trait implementations.

mod conditions;
mod implementations;
mod lifetimes;
mod projections;
mod slots;

pub(super) use conditions::{arithmetic, ordinary_trait, read_impl, same_borrow};
pub(super) use implementations::subject;
pub(super) use lifetimes::needs_static;
pub(super) use projections::{definitions, prepare};
pub(super) use slots::{alias_prefix, argument_count, argument_shape, standard_count};
