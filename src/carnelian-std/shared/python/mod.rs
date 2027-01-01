//! Pointers to objects that Python has, too. Every thread of Python can use them.
//!
//! - `attachment`: whether this thread is attached to the Python that has the objects
//! - `pointer`, `guards`: the pointer, and what it lends. Each step checks
//! - `entered`: the same steps inside of a function that has checked where it begins
//! - `constant`: a value that is made once for all threads
//! - `depth`: how deep things may stand inside of each other
//! - `pickled`: what stands for an object while `pickle` has it
//! - `values`: what the pointer can do because the value can
//!
//! All this needs one CPython with a GIL in the process, that is not unloaded or started again, and
//! whose names no other library takes. Code that lets go of the GIL has it back when it returns, and
//! does not go on with the stack of another thread. PyO3 asks for the last two as well.

mod attachment;
mod constant;
mod depth;
mod entered;
mod guards;
pub mod pickled;
mod pointer;
#[cfg(doctest)]
mod refused;
#[cfg(test)]
mod tests;
mod values;

pub use crate::errors::carried::{earlier, exception, held};
#[cfg(feature = "own")]
pub(crate) use attachment::{is_attached, require};
pub use attachment::{own, Attached};
pub use constant::Constant;
pub use depth::{inside, too_deep, DEEPEST};
pub use entered::{new_in, Handle, HandleExt, Held, ReadingIn, WritingIn};
pub use guards::{Reading, Writing};
#[cfg(feature = "own")]
pub(crate) use pointer::still;
pub use pointer::{alone, place, shared, Content, Crosses, List, Pointer, Shared, Unusable};
