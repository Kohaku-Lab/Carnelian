//! Values that say something twice.
//!
//! - `twice`: borrows, copies and brackets that change nothing
//! - `blocks`: braces at the end of others, and a name for a place that is used at once
//! - `chains`: methods one after the other
//! - `nothing`: `None` right where it is given
//! - `owned`: what is in a copy that nobody else has, without another copy

mod blocks;
mod chains;
mod nothing;
mod owned;
mod twice;

pub use blocks::last_blocks;
pub use nothing::nothing;
pub use owned::owned;
pub use twice::values;
