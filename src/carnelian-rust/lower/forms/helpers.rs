//! The functions the compiler adds.

/// A function the compiler adds to a file that needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Helper {
    /// Begins a calculation that notices when a number does not fit.
    Int,
    /// Gives an item of a list, counted from either end.
    Item,
    /// Compares two floats.
    Order,
    /// Gives a stretch of a list, counted from either end.
    Slice,
}
