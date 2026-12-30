//! What every operation does: which of its arguments it looks at, changes, keeps or takes, what comes
//! of it, and how Rust writes it. Whoever has to know asks here, and nobody else says it again.

mod builtins;
mod contract;
mod inferred;

#[cfg(test)]
mod tests;

pub use builtins::{of_function, of_method, of_operator};
pub use contract::{Contract, Gives, Moves, Runs, Use};
pub use inferred::{settle, Effects};
