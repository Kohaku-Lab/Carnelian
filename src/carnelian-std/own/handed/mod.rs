//! What Python has of things that stand right inside of others, and how it puts things there.
//!
//! - `whole`: a pointer of Python to a thing that stands alone
//! - `place`: a name of Python for a part, which ends when the part moves
//! - `held`: what one object of Python stands for now
//! - `hands`: objects that leave Python, all of them or none
//! - `parts`: how each type is shown to Python where it stands, and how Python puts one there
//! - `lists`, `dicts`: the list and the dict of Python that are those of an object

mod dicts;
mod hands;
mod held;
mod lists;
mod parts;
mod place;
#[cfg(test)]
mod tests;
mod whole;

pub use dicts::OwnDict;
pub use hands::Hands;
pub use held::{Fixed, Held, Pinned};
pub use lists::OwnList;
pub use parts::{put, Key, Name, Part, Runs};
pub use whole::Whole;
