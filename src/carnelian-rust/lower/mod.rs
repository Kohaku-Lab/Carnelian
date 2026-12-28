//! Program to the few forms the backends know. What the language means is decided here.

pub mod forms;

mod declarations;
mod errors;
mod names;
mod plan;
mod python;
mod statements;
mod types;
mod values;

pub use declarations::lower;
pub use names::name;
