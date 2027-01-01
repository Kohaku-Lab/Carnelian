//! Diagnostics: a kind, a position, what is wrong, and the repairs to choose from.

mod diagnostic;
mod edit;
mod missing;
mod render;

pub use diagnostic::{Diagnostic, Kind, Repair};
pub use edit::Edit;
pub use missing::missing;
pub use render::render;

#[cfg(test)]
mod tests;
