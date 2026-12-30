//! Text to tree and back: tokens, the syntax tree, the parser, the writer, and how a program is laid out.

pub mod tree;

mod layout;
mod lexer;
mod parser;
mod token;
mod writer;

pub use layout::{format, NoLayout};
pub use lexer::comments;
pub(crate) use lexer::{lex, Texts};
pub(crate) use parser::imports;
pub use parser::parse;
pub(crate) use token::{Kind, Token};
pub use token::{KEYWORDS, MARKS};
pub(crate) use writer::write_pattern;
pub use writer::{write, write_head, write_param, write_type, write_value};

#[cfg(test)]
mod tests;
