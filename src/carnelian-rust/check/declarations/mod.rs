//! What stands at the left edge of a file.

mod classes;
mod errors;
mod fields;
mod functions;
mod module;
mod named;
mod open;
mod params;
mod projections;
mod properties;
mod python;
mod shaped;
mod types;

pub use module::{check, check_target};
pub use open::{is_far, methods_name, with_types, Choice, Contract, KindFacts, SELF};
pub use shaped::{binding, is_entered, BEFORE, BEGIN, ENTERED, GIVEN, INIT, LEFT, NEW, OPEN};
