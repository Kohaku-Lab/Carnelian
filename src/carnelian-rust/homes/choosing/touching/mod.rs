//! What a line may change, and what nobody but its own name leads to.
//!
//! - `touches`: the types of what a line changes or looks at
//! - `alone`: new things that nobody else has had yet

mod alone;
mod touches;

pub use alone::known;
pub use touches::*;
