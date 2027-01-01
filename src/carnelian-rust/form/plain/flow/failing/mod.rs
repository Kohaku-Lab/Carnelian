//! Calls that may fail, and the lines of a `try` with those of each `except`.
//!
//! - `catching`: both of them
//! - `direct`: an `except` right where the error of a single call comes to it
//! - `families`: open and concrete error payloads
//! - `fields`: fields projected from a concrete failure or an error family
//! - `gone`: what goes away before that `except` begins
//! - `relaying`: the types that receive a rethrown failure

mod catching;
mod direct;
mod families;
mod fields;
mod gone;
mod relaying;
