//! What the compiler adds.

/// A function or a type the compiler adds to a file that needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Helper {
    /// Gives an int without its sign.
    Abs,
    /// Checks the result of bigint arithmetic.
    BigResult,
    ParseBigInt,
    ReprBigInt,
    ShownBigInt,
    /// Conversion between a JSON document and a typed record.
    JsonRecords,
    /// The best item of a comprehension so far.
    Best,
    /// Writes a bool as text.
    BoolText,
    /// Compares two values and describes both on failure.
    Check,
    /// A code point as a character.
    Chr,
    /// Collects named arguments, rejecting duplicate names.
    Options,
    /// One character or byte as a number.
    Ord,
    OrdByte,
    /// Standard input and output with a prompt or line ending.
    Input,
    PrintWith,
    /// Uppercases the first character of a text and lowercases the rest.
    Capitalize,
    /// Centers a text within a character width.
    Center,
    /// One character of a text by index.
    CharAt,
    /// Writes what is still waiting, and closes a file.
    Chars,
    Close,
    /// Gives a count of Rust as an int of the language.
    Count,
    /// Gives the pieces of a text between places where another stands.
    Cut,
    /// Reads a text from bytes.
    Decode,
    /// Updates a set in place with its symmetric difference against another.
    DifferSet,
    /// Takes out the last entry of a dict.
    DictPopItem,
    /// Gets a value from a dict, or inserts and returns a default.
    DictSetDefault,
    /// Inserts every entry of one dict into another.
    DictUpdate,
    /// Divides two floats.
    Divide,
    /// Divides two ints, as near as a float can be.
    DivideInts,
    /// Gives the value for a key.
    Entry,
    /// Gives the value for a key, to change it.
    EntryMut,
    /// Compares an int with a float as they are, without rounding.
    Exact,
    /// Gives the first of several values, in some order.
    First,
    /// Gives an int as one of another size.
    Fit,
    /// The number by which a dict finds something.
    Hash,
    HashAll,
    HashOwn,
    /// Writes a float with a number of digits behind the point.
    Fixed,
    /// Writes a float as text.
    FloatText,
    /// Divides two floats and rounds down.
    FloorDivide,
    /// Puts commas between the thousands.
    Grouped,
    /// Writes bytes as digits.
    Hex,
    /// Puts an item into a list.
    Insert,
    /// Begins a calculation that notices when a number does not fit.
    Int,
    /// Lets such a calculation divide.
    IntDivide,
    /// Lets such a calculation have powers.
    IntPower,
    /// Keeps only members of a set that are also in another.
    IntersectSet,
    /// Checks whether a text has only alphabetic characters.
    IsAlpha,
    /// Checks whether a text has only digit characters.
    IsDigit,
    /// Checks whether a text has only whitespace characters.
    IsSpace,
    /// Gives an item of a list, counted from either end.
    Item,
    /// Gives an item of a list, to change it.
    ItemMut,
    /// Makes one list of two.
    Join,
    /// Goes through a file line by line.
    Lines,
    /// Counts occurrences of an item in a list.
    ListCount,
    /// Finds the index of an item in a list.
    ListIndex,
    /// Removes the first matching item from a list.
    ListRemove,
    /// Left-aligns a text within a character width.
    Ljust,
    /// Stops because a value is empty.
    Nothing,
    /// Opens a file to read it.
    Open,
    /// Opens a file to write it.
    OpenTo,
    /// Compares two floats.
    Order,
    /// Compares two values of a type that is chosen later.
    OrderAny,
    /// The error of a text that is no number.
    ParseError,
    /// Reads a float from a text.
    ParseFloat,
    /// Reads an int from a text.
    ParseInt,
    /// Takes an item out of a list.
    Pop,
    /// Takes a member out of a set.
    PopMember,
    /// Multiplies a float by itself.
    Power,
    /// Counts with steps.
    Range,
    /// Reads the rest of an open file.
    Read,
    /// Reads a file.
    ReadText,
    /// Gives what is left when two floats are divided.
    Remainder,
    /// Takes an entry out of a dict.
    Remove,
    /// Takes something out of a set.
    RemoveMember,
    /// Removes a leading prefix from a text, once.
    RemovePrefix,
    /// Removes a trailing suffix from a text, once.
    RemoveSuffix,
    /// Makes a list of one that comes several times.
    Repeat,
    /// Writes a list or an object as text.
    Repr,
    /// Writes a dict as text.
    ReprDict,
    /// Writes a set as text.
    ReprSet,
    /// Writes numbers that have only so much room as text.
    ReprSized,
    /// Writes a tuple as text.
    ReprTuple,
    /// Right-aligns a text within a character width.
    Rjust,
    /// Gives one of several pieces of a text.
    Piece,
    /// Gives a key of a dict a value that is made of the one before.
    Renew,
    /// Rounds a float to an int.
    Round,
    /// Lets a calculation work with the bits of an int.
    IntBits,
    /// Writes values of a type that is chosen later as text.
    Shown,
    /// Gives a stretch of a list, counted from either end.
    Slice,
    /// Deletes a slice of a list in place.
    SliceDel,
    /// Computes the indices selected by a stepped slice.
    SliceIndices,
    /// Gives a stretch of a list, to change its items.
    SliceMut,
    /// Replaces a slice of a list in place.
    SliceSet,
    /// Copies items from a stepped slice of a list or bytes.
    SliceStep,
    /// Puts a list in the order of keys that were worked out before.
    SortByKeys,
    /// Cuts a text at every place where another stands.
    Split,
    /// Cuts a text at every Unicode line boundary.
    SplitLines,
    /// Cuts a text where there is space.
    SplitSpace,
    /// Gives a value, or stops with the error that is there instead.
    Stop,
    /// Takes the space off both ends of a text.
    Strip,
    /// Removes every member of one set from another.
    SubtractSet,
    /// Adds up ints.
    Sum,
    /// Adds up floats.
    SumFloats,
    /// Counts non-overlapping substring occurrences in a text.
    TextCount,
    /// Finds a substring in a text by character index.
    TextFind,
    /// Finds a required substring in a text by character index.
    TextIndex,
    /// Slices characters from a text.
    TextSlice,
    /// Copies characters from a stepped slice of a text.
    TextSliceStep,
    /// Converts a text to title case.
    Title,
    /// An integer sum as the terms arrive.
    Total,
    /// A compensated sum as the terms arrive.
    TotalFloats,
    /// Lets two items of a list change places.
    Swap,
    /// Makes bytes of ints.
    ToBytes,
    /// Gives a float without what is behind its point.
    Whole,
    /// Gives the pieces of a text between its space.
    Words,
    /// Writes a text to an open file.
    Write,
    /// Writes a file.
    WriteText,
    /// Pads a text on the left with zeros.
    Zfill,
    /// Fills up a number with zeros.
    Zeros,
}

impl Helper {
    /// The helpers that this one needs.
    pub fn needs(self) -> &'static [Helper] {
        match self {
            Helper::SplitSpace => &[Helper::Words],
            Helper::TextIndex => &[Helper::TextFind],
            Helper::SliceStep | Helper::SliceSet | Helper::SliceDel | Helper::TextSliceStep => {
                &[Helper::SliceIndices]
            }

            Helper::ShownBigInt => &[Helper::Shown, Helper::ReprBigInt],
            Helper::ReprBigInt => &[Helper::Repr],
            Helper::ParseBigInt | Helper::ParseFloat | Helper::ParseInt => {
                &[Helper::ParseError, Helper::Strip]
            }

            Helper::Repr => &[Helper::BoolText, Helper::FloatText],
            Helper::ReprDict | Helper::ReprSet | Helper::ReprSized | Helper::ReprTuple => {
                &[Helper::Repr]
            }
            Helper::Check | Helper::Shown => &[Helper::Repr],
            Helper::Decode => &[Helper::ParseError],
            _ => &[],
        }
    }
}
