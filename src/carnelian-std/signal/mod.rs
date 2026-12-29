//! Cooperative Ctrl+C handling for the whole program.

mod interrupt;

pub use interrupt::interrupted;
#[cfg(feature = "term")]
pub(crate) use interrupt::raw_interrupt;
