//! What a call gives, keeps and changes.
//!
//! - `giving`: what one does with what it gets
//! - `above`: methods that run where a class above or a trait is called

mod above;
mod giving;

pub use above::{above, giving_more, stands_for, stands_in, unknown, Above};
pub use giving::Summary;
