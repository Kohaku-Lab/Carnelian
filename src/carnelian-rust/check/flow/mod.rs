//! What is known at a line, on every way that leads there.

mod blocks;
mod known;
mod live;
mod names;
mod state;
mod written;

pub use names::Binding;
pub use state::{Gone, Loop, State};
pub use written::{given_everywhere, mentions, Mention};
