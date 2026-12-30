//! Readable Rust source, and what each of its lines comes from.

mod comments;
mod declarations;
mod docs;
mod errors;
mod helpers;
mod statements;
mod text;
pub mod values;

pub use comments::with_comments;
pub use declarations::print;
pub use docs::doc;
pub use text::{Frame, Rust};

/// Runtime source that maps a Rust backtrace to Carnelian frames.
pub const TRACEBACK: &str = include_str!("sources/traceback.rs");

#[cfg(test)]
mod tests;
