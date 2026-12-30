//! The functions the compiler adds to a file. They stand in a module `crn` at its end.
//!
//! `sources/` holds their Rust, with `{FILE}` where the name of the `.crn` file belongs.

mod pointers;
mod references;
mod table;
mod used;
mod write;

pub use references::{copies_data, name as handle_name};
pub use write::{path, write};
