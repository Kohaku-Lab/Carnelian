//! Names for the parts that stand right inside of something.
//!
//! - `names`: the way to each part that has a name now
//! - `item`: a name for an item of a list
//! - `entry`: a name for a value of a dict
//! - `field`: a name for what is in a field
//! - `present`: a name for what is in an option
//! - `yielding`: what more there is to know of the names that Python has

mod entry;
mod field;
mod item;
mod names;
mod present;
#[cfg(test)]
mod tests;
#[cfg(feature = "python")]
mod yielding;

pub(super) use entry::step_to;
pub use entry::Entry;
pub use field::Field;
pub(super) use item::place;
pub use item::Item;
pub(super) use names::Step;
pub use names::{Names, Trail};
pub use present::Present;
#[cfg(feature = "python")]
pub(super) use yielding::{Ends, Kept, Spot};
