//! Errors in the place of one above them. That one has the whole error inside, beside what it holds itself.
//!
//! - `exception`: an error carried without knowing its exact class
//! - `family`: what every kind of an error does, once in the file of that error
//! - `kind`: an error that is a kind of another one
//! - `parsed`: parse failures across module boundaries
//! - `said`: an error in a line that tells of it

mod exception;
mod family;
mod kind;
mod parsed;
mod said;

pub use exception::{Exception, IndexError, RuntimeError, TypeError, ValueError};
pub use parsed::Parsed;
pub(crate) use said::said;
