//! Text to tree and back: tokens, the syntax tree, the parser and the writer.

pub mod tree;

mod lexer;
mod parser;
mod token;
mod writer;

pub use lexer::comments;
pub use parser::parse;
pub use token::{KEYWORDS, MARKS};
pub use writer::{write, write_head, write_param, write_value};

#[cfg(test)]
mod tests;
