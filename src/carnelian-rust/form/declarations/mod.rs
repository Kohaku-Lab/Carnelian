//! A checked module's declarations. The body writer sees the finished signature of every function.

mod classes;
mod decorators;
mod dependencies;
mod errors;
mod file;
mod functions;
mod traits;

pub use errors::{imported_errors, Errors};
pub use file::{defaults, module};
pub use functions::given;
pub use traits::on_str;

#[cfg(test)]
mod tests;
