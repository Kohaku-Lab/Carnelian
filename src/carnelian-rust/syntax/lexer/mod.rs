//! Text to tokens.

mod formats;
mod indentation;
mod inline;
mod pieces;
mod scan;
mod texts;
mod verbatim;

pub(crate) use pieces::decimal;
pub use scan::{comments, header, lex};
pub use verbatim::Texts;
