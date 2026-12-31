//! Functions that are values: `lambda`, a `def` in another one, and the name of a function.

mod callable;
mod calling;
mod inner;
mod key;
mod names;
mod new;
mod recursion;
mod stored;

pub use calling::opened;
pub use recursion::Recursive;
