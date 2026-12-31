//! Types that are chosen later: those in the brackets of a declaration, and what a trait promises.

mod added;
mod choosing;
mod contracts;
mod generics;
mod kinds;
mod records;
mod rust;

pub use added::{is_far, methods_name};
pub use choosing::{with_types, Choice};
pub use contracts::{Contract, SELF};
pub use generics::is_only_lent;
pub use kinds::KindFacts;
