//! Calls that may fail, and the lines of a `try` with those of each `except`.
//!
//! - `catching`: both of them
//! - `direct`: an `except` right where the error of a single call comes to it

mod catching;
mod direct;
