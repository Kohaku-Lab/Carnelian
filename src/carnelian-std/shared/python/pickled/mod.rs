//! Objects and collections on their way through `pickle`.
//!
//! Python gets another wrapper each time that it asks for the same object, and `pickle` knows things by their
//! wrapper. So what has a pointer goes as a `Kept`, of which there is one for each thing while somebody has it. What
//! was one thing is one again.

//!
//! - `kept`: what stands for one thing
//! - `leaving`: the way to `pickle`
//! - `back`: the way back to Rust

mod back;
mod kept;
mod leaving;

pub use back::*;
pub use kept::Kept;
pub use leaving::{Again, Leaving, PARTS, SHARED, WHOLE};
