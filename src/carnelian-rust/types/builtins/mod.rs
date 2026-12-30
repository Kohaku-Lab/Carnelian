//! The functions, methods and errors that no program has to declare.

mod functions;
mod methods;

pub use functions::Function;
pub use methods::{
    Method, OF_BYTES, OF_DICTS, OF_FLOATS, OF_INTS, OF_LISTS, OF_SETS, OF_TEXTS, OF_TUPLES,
};

/// The errors of the language.
pub const ERRORS: [&str; 2] = ["IoError", "ParseError"];
