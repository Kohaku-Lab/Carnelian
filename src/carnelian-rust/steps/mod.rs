//! Program to steps: what a function does, one thing after the other. Nothing here knows Rust, and
//! nothing behind here knows how the program was written.
//!
//! - `step`: what a step is, and `below` what is inside of one
//! - `writer`: writes them in order, and numbers what they keep
//! - `values`: a step for each part of a value, from left to right
//! - `statements`: lines, and the ways out of them
//! - `closures`: what a function in another one sees of it
//! - `text`: steps as text, to read and to compare

mod below;
mod closures;
mod done;
mod place;
mod statements;
mod step;
mod text;
mod values;
mod writer;

pub use below::{ends, param_of};
pub use place::{LentBy, Link, Place, Seen, Shape};
pub use step::{Body, Caught, Does, Kept, Kind, Line, Make, Slot, Step, Way};
pub use text::{text, text_with};
pub use values::gives_own;
pub use writer::{for_views, steps, Missing};
