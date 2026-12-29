//! Readable Rust source, and what each of its lines comes from.

mod comments;
mod declarations;
mod docs;
mod errors;
mod heads;
mod helpers;
mod statements;
mod text;
pub mod values;

pub use comments::with_comments;
pub use declarations::print;
pub use docs::doc;
pub use text::Rust;
