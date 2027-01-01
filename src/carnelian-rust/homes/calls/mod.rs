//! What a call gives, keeps and changes.
//!
//! - `giving`: what one does with what it gets
//! - `above`: methods that run where a class above or a trait is called
//! - `values`: functions that are values, and generators
//! - `written`: functions that the program writes

mod above;
mod giving;
mod values;
mod written;

pub use above::{above, giving_more, stands_for, stands_in, unknown, Above};
pub use giving::Summary;
