//! Cooperative Ctrl+C handling for the whole program.

mod interrupt;

pub use interrupt::interrupted;
