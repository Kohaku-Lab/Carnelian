//! Source files and positions in them. Every later stage points back to the text through these.

mod file;
mod span;

pub use file::{Place, SourceFile};
pub use span::Span;

#[cfg(test)]
mod tests;
