//! Diagnostics: a kind, a position, what is wrong, and the repairs to choose from.

mod diagnostic;
mod render;

pub use diagnostic::{Diagnostic, Kind, Repair};
pub use render::render;

#[cfg(test)]
mod tests;
