//! Cases that are tried one after the other, as somebody would write them in Rust.
//!
//! - `chain`: blocks that each ask first become `if` and `else`
//! - `choices`: a variable that gets one of two values gets it in one line
//! - `arms`: such a chain about one value becomes a `match`
//! - `narrow`: a test of an option and a name for what is in it, in one pattern
//! - `literals`: one checked subject against integer, boolean or string literals
//! - `variants`: an arm that names the value in a union

mod arms;
mod chain;
mod choices;
mod literals;
mod narrow;
mod variants;

pub use chain::{cases, said_once_in, with_word};
pub use choices::choices;
pub use narrow::narrow;
