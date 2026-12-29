//! Terminal sessions, key events and cursor operations.

mod display;
mod keys;
mod screen;

pub use display::{clear_screen, move_to, size};
pub use screen::{enter, leave, poll_key, read_key};

#[cfg(test)]
mod tests;
