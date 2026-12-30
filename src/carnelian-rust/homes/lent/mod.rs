//! What a function only borrows from its caller.
//!
//! - `holding`: which objects somebody has afterwards, by what a step does
//! - `views`: what the first line says is only lent, and has to stay with its owner
//! - `staying`: which other parameters stay with the caller, too

mod holding;
mod staying;
mod views;

pub use holding::doubles;
pub use staying::{lends, Lends};
pub use views::kept;
