//! The functions the compiler adds.

/// A function the compiler adds to a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Helper {
    /// Gives a number, or stops when it did not fit.
    Fits,
}
