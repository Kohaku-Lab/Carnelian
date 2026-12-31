//! Whose each value is, along every way through a function.
//!
//! - `walk`: from step to step
//! - `leaving`: the ways out of blocks, and what runs on them
//! - `state`: what is known at one line, and what a line changes about it

mod guards;
mod leaving;
mod state;
mod walk;

pub use walk::Flow;
