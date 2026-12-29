//! Streaming hashes and message authentication for `std.hashlib`.

mod fixed;
mod state;
mod variable;

pub use state::{crc32, State};
