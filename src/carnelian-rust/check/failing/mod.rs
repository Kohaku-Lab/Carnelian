//! Errors: which of them come where, and what is known there.
//!
//! - `trying`: `try` with its handlers and its `finally`
//! - `handling`: what an `except` knows of its error
//! - `exits`: where an error goes to
//! - `given`: variables that get a value in a `try`
//! - `closing`: the first line and the body of `__exit__`
//! - `cleanup`: the errors of closing scopes while a wait is cancelled
//! - `callbacks`: function values that fail in a way that their place does not allow

mod callbacks;
mod cleanup;
mod closing;
mod exits;
mod given;
mod handling;
mod trying;

pub use callbacks::{Accepts, CallbackIssue};
pub use exits::{original_error, Catching};
pub use handling::Caught;
pub use trying::Written;
