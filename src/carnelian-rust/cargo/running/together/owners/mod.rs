//! The modules that define what several files share.
//!
//! - `places`: in which file something stands that several of them use
//! - `library`: modules of the standard library, and what errors keep of those before them
//! - `unions`: unions of types
//! - `classes`: what other files ask of a class

mod classes;
mod library;
mod places;
mod unions;

pub use classes::ClassRequests;
pub use library::Modules;
pub use places::Places;
pub use unions::Unions;
