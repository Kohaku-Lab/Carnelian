//! Classes that others are a kind of.
//!
//! Such a class has two handles. The exact one is for an object of this very class, and has the bodies of the
//! methods. The other one may also lead to an object of a class below, and asks the object itself.
//!
//! - `open`: the trait of a class for all of its kinds, and the handle that asks
//! - `answers`: how that one is compared, written as a record and copied
//! - `member`: how one class is a kind of those above it, and of itself

mod answers;
mod member;
mod open;

pub use member::member;
pub use open::open;

/// What brings a handle and its pointer together, whether Python has it, too, or not.
const HANDLE: &str = "carnelian_std::own::kin::Handle";
