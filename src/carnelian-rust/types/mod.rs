//! Types, and what the language brings along.

pub mod builtins;
pub mod rust;

mod foreign;
mod named;
mod names;
mod numbers;
mod open;
mod own;
mod ty;

pub use foreign::Foreign;
pub use named::{is_of_project, ClassName, Limit, Named, Size};
pub use names::{in_file, said, short};
pub use numbers::{Floats, Integers, Numbers};
pub use open::{Can, Chosen, Signature, Taken, TypeParam};
pub use ty::Type;
