//! Tokens to the syntax tree, with everything that is wrong said in one run.

mod cursor;
mod declarations;
mod statements;
mod values;

pub use declarations::{imports, parse};
