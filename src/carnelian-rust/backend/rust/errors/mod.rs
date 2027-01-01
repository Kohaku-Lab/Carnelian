//! Errors, and types for one of several.
//!
//! - `error`: the class of an error
//! - `kinds`: errors in the place of one above them
//! - `history`: the errors that came before one
//! - `sets`: one of several errors, and how others turn into it

mod error;
mod history;
mod kinds;
mod sets;

pub use error::error;
pub use history::connection;
pub use sets::{error_set, parse_error};
