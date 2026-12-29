//! Random bytes from the operating system.

mod bytes;

pub use bytes::os_random;

#[cfg(test)]
mod tests;
