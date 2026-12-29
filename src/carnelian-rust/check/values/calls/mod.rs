//! Calls: what is called, and whether it gets what it takes.

mod arguments;
mod builtins;
mod callee;
mod forms;
mod methods;
mod sizes;
mod sorting;

pub use arguments::{many, Given};
pub use sizes::{as_it_is, kept_in, widened, written_in};
