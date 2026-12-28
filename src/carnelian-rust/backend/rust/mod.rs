//! Readable Rust source, and what each of its lines comes from.

mod declarations;
mod docs;
mod errors;
mod helpers;
mod statements;
mod text;
pub mod values;

pub use declarations::print;
pub use docs::doc;
pub use text::Rust;
