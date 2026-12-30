//! A checked module's declarations. The body writer sees the finished signature of every function.

mod classes;
mod dependencies;
mod errors;
mod file;
mod functions;
mod traits;

pub use errors::{imported_errors, Errors};
pub use file::{defaults, module};
pub use functions::given;

#[cfg(test)]
mod tests;
