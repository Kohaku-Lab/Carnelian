//! Program to the few forms the backends know. What the language means is decided here.

pub mod forms;

mod borrowing;
mod declarations;
mod names;
mod statements;
mod types;
mod values;

pub use declarations::lower;
