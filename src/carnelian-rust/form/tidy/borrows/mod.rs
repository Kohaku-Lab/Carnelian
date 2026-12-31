//! Lines that read one object several times, and open it once for all of them.
//!
//! - `together`: one borrow for several lines, or a field right in the line that needs it
//! - `constants`: one handle for two lines that look into the same constant
//! - `still`: which lines run nothing of the program

mod constants;
mod still;
mod together;

pub use together::borrows;
