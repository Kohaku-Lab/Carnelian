//! Values that say something twice.
//!
//! - `twice`: borrows, copies and brackets that change nothing
//! - `chains`: methods one after the other
//! - `owned`: what is in a copy that nobody else has, without another copy

mod chains;
mod owned;
mod twice;

pub use owned::owned;
pub use twice::values;
