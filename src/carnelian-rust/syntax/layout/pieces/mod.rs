//! What the lines of a file consist of.

mod brackets;
mod leaf;
mod line;
mod reading;
mod roles;
mod texts;
mod width;

pub use leaf::{Kind, Leaf};
pub use line::{Line, WIDTH};
pub use reading::{rows, Row, What};
pub use roles::{COMMA, DOT};
pub use texts::docs;
