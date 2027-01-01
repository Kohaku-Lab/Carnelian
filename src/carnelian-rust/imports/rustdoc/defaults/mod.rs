//! Rust type arguments hidden behind defaults at the language boundary.

mod implementations;
mod slots;

pub(super) use implementations::subject;
pub(super) use slots::{alias_prefix, check_tail};
