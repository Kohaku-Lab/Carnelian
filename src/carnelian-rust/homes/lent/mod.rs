//! What a function only borrows from its caller.
//!
//! - `guests`: what is lent and knows of the names for its parts
//! - `holding`: which objects somebody has afterwards, by what a step does
//! - `saying`: what a program writes for something inside of something else
//! - `views`: what the first line says is only lent, and has to stay with its owner
//! - `staying`: which other parameters stay with the caller, too

mod guests;
mod holding;
mod saying;
mod staying;
mod views;

pub use guests::guests;
pub use holding::doubles;
pub use staying::{lends, Lends};
pub use views::kept;
