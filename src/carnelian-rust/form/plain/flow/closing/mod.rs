//! How a scope is closed, once for all the ways out of it.
//!
//! - `exits`: the ways out of a scope, and what each carries
//! - `failures`: an error that meets another one
//! - `results`: a scope whose failures go to the caller
//! - `scopes`: a scope with several ways out
//! - `walks`: a walk over what has to be closed

mod exits;
mod failures;
mod results;
mod scopes;
mod walks;

pub(in crate::form::plain) use exits::{Exits, Route};
pub(in crate::form::plain) use failures::attach;
