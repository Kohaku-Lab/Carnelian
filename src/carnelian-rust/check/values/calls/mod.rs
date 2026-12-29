//! Calls: what is called, and whether it gets what it takes.

mod arguments;
mod builtins;
mod callee;
mod counts;
pub(crate) mod forms;
mod method_args;
mod methods;
mod packing;
mod sizes;
mod sorting;

pub use arguments::{says_no_type, Given};
pub use counts::many;
pub use sizes::{as_it_is, kept_in, widened, written_in};
