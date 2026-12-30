//! Text to tokens.

mod indentation;
mod inline;
mod pieces;
mod scan;
mod texts;
mod verbatim;

pub use scan::{comments, header, lex};
pub use verbatim::Texts;
