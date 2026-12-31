//! The variables of a function: one for each slot, with its name, the line before which it begins, and
//! whether it needs `mut`.
//!
//! - `anywhere`: which may lead to a thing that stands right in something else
//! - `seen`: where the steps name each slot
//! - `begins`: the block in which each variable begins
//! - `ways`: what is true of a variable on every way through the function
//! - `names`: what each is called
//! - `types`: the types that are written on them

mod anywhere;
mod begins;
mod names;
mod seen;
mod types;
mod ways;

pub use anywhere::anywhere;
pub use begins::Begins;
pub use names::is_value;
pub use names::Names;
pub use seen::How;
pub use ways::{changing, unread};
