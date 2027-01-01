//! Errors that change while something else has the same one.
//!
//! An error is a value, so a list, a field, a function or another name that has it has one of its own, which would
//! not see the change.
//! - `lines`: the lines of a function in their order, and which of them may run before others
//! - `same`: the slots that have the same error, and what happens to it
//! - `changes`: what cannot change, and what the other functions of a project have to know

mod changes;
mod lines;
mod same;

pub use changes::changes;
