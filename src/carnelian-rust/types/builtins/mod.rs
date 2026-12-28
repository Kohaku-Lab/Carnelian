//! The functions, methods and errors that no program has to declare.

mod functions;
mod methods;

pub use functions::Function;
pub use methods::Method;

/// The errors of the language.
pub const ERRORS: [&str; 2] = ["IoError", "ParseError"];
