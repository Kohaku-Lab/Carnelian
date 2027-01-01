//! Errors in the place of one above them. That one has the whole error inside, beside what it holds itself.
//!
//! - `family`: what every kind of an error does, once in the file of that error
//! - `kind`: an error that is a kind of another one
//! - `said`: an error in a line that tells of it

mod family;
mod kind;
mod said;

pub(crate) use said::said;
