//! What the compiler adds.

/// A function or a type the compiler adds to a file that needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Helper {
    /// Compares an int with a float as they are, without rounding.
    Exact,
    /// Begins a calculation that notices when a number does not fit.
    Int,
    /// Gives an item of a list, counted from either end.
    Item,
    /// Stops because a value is empty.
    Nothing,
    /// Compares two floats.
    Order,
    /// The error of a text that is no number.
    ParseError,
    /// Reads a float from a text.
    ParseFloat,
    /// Reads an int from a text.
    ParseInt,
    /// Reads a file.
    ReadText,
    /// Gives a stretch of a list, counted from either end.
    Slice,
    /// Puts a list in the order of keys that were worked out before.
    SortByKeys,
    /// Gives a value, or stops with the error that is there instead.
    Stop,
    /// Takes the space off both ends of a text.
    Strip,
    /// Gives a float without what is behind its point.
    Whole,
    /// Writes a file.
    WriteText,
}

impl Helper {
    /// The helpers that this one needs.
    pub fn needs(self) -> &'static [Helper] {
        match self {
            Helper::ParseFloat | Helper::ParseInt => &[Helper::ParseError, Helper::Strip],
            _ => &[],
        }
    }
}
