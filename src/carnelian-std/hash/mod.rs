//! One-shot hashes and extendable-output functions for `std.hash`.

mod fixed;
mod variable;
mod xof;

#[cfg(test)]
mod tests;

pub use fixed::*;
pub use variable::*;
pub use xof::*;
