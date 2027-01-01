//! What every operation does: which of its arguments it looks at, changes, keeps or takes, what comes
//! of it, and how Rust writes it. Whoever has to know asks here, and nobody else says it again.

mod builtins;
mod contract;
mod crates;
mod inferred;

#[cfg(test)]
mod tests;

pub use builtins::{big_range, called, changes, is_quiet, of_function, of_method, of_operator};
pub use contract::{Contract, Gives, Iteration, Moves, Runs, Use};
pub use crates::{crate_use, from_rust, of_crate, to_rust, Conversion};
pub use inferred::{settle, Effects};
