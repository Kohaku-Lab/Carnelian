//! What a person would leave out: names that only stand for others, and values that say something twice.
//!
//! - `names`: a name for a while only, and what is opened for a single line
//! - `same`: one name for things that are not there at the same time
//! - `values`: borrows, copies and brackets that change nothing
//! - `chains`: methods one after the other
//! - `texts`: texts and conditions right in the template or the `assert!` that says them
//! - `sorting`: a list that is sorted by keys right where it is
//! - `going`: all lines and all values of a function, from the inside to the outside

mod chains;
mod going;
mod names;
mod same;
mod sorting;
mod texts;
mod values;

pub use going::{each_value, given};
pub use names::{names, opens_own};
pub use same::same_names;
pub use sorting::sorting;
pub use texts::texts;
pub use values::values;
