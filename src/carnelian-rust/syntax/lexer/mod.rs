//! Text to tokens.

mod indentation;
mod inline;
mod pieces;
mod scan;
mod texts;

pub use scan::lex;
