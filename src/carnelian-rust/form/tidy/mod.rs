//! What a person would leave out: names that only stand for others, and values that say something twice.
//!
//! - `names`: names that are there for a while only, and those with a line behind them
//! - `values`: borrows, copies and brackets that change nothing
//! - `borrows`: an object that several lines read, opened once
//! - `texts`: texts and conditions right in the template or the `assert!` that says them
//! - `sorting`: a list that is sorted by keys right where it is
//! - `going`: all lines and all values of a function, from the inside to the outside

mod borrows;
mod going;
mod names;
mod readers;
mod sorting;
mod texts;
mod values;

pub use borrows::borrows;
pub use going::{each_block, each_value, given};
pub use names::{called, names, opens_own, same_names};
pub use readers::Readers;
pub use sorting::sorting;
pub use texts::texts;
pub use values::{last_blocks, nothing, owned, values};
