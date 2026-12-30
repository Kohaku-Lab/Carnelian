//! Cases that are tried one after the other, as somebody would write them in Rust.
//!
//! - `chain`: blocks that each ask first become `if` and `else`
//! - `arms`: such a chain about one value becomes a `match`

mod arms;
mod chain;

pub use chain::{cases, with_word};
