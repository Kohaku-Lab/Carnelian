//! What a function does, as steps.
//!
//! - `line`: the steps in their order, and what they keep
//! - `does`: what one of them can do with what is in the slots

mod does;
mod line;

pub use does::Does;
pub use line::{Body, Caught, Kept, Kind, Line, Make, Slot, Step, Way};
