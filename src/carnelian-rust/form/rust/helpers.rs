//! What the compiler adds.

/// A function or a type the compiler adds to a file that needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Helper {
    /// Gives an int without its sign.
    Abs,
    BlockOn,
    /// Checks the result of bigint arithmetic.
    BigResult,
    ParseBigInt,
    ReprBigInt,
    ShownBigInt,
    /// Conversion between a JSON document and a typed record.
    JsonRecords,
    /// The best item of a comprehension so far.
    Best,
    /// Bytes operations: search, split, replace, partition, and trim.
    BytesCount,
    BytesFind,
    BytesIndex,
    BytesPartition,
    BytesReplace,
    BytesSplit,
    BytesSplitLines,
    BytesStrip,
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
    /// Text case conversions.
    Capitalize,
    Casefold,
    Swapcase,
    Title,
    /// Padding and tab expansion on texts.
    Center,
    ExpandTabs,
    Ljust,
    Rjust,
    Zfill,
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
    FirstAt,
    /// Checks a byte slice against the length required by a Rust array.
    ByteArray,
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
    /// Text character-class predicates.
    IsAlpha,
    IsCase,
    IsDigit,
    IsSpace,
    /// Gives an item of a list, counted from either end.
    Item,
    /// Gives an item of a list, to change it.
    ItemMut,
    /// Makes one list of two.
    Join,
    /// Goes through a file line by line.
    Lines,
    /// Counts an item in a list, finds its index, or removes the first one.
    ListCount,
    ListIndex,
    ListRemove,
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
    /// Removes a leading prefix or trailing suffix, or partitions a text.
    Partition,
    RemovePrefix,
    RemoveSuffix,
    /// Makes a list of one that comes several times.
    Repeat,
    /// Writes a value or specific type as text.
    Repr,
    ReprBool,
    ReprBox,
    ReprBytes,
    ReprDict,
    ReprFloat,
    ReprFloat32,
    ReprInt,
    ReprList,
    ReprNone,
    ReprOption,
    ReprSet,
    ReprRound,
    ReprShared,
    ReprSized,
    ReprStr,
    ReprTuple,
    ReprWritten,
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
    ShownShared,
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
    /// Splits a text by separator, limit, line boundary, or whitespace.
    Split,
    SplitLines,
    SplitN,
    SplitSpace,
    /// Gives a value, or stops with the error that is there instead.
    Stop,
    /// Stops with the name of a Rust call that supplies no error message.
    StopUnit,
    /// Takes the space off both ends of a text.
    Strip,
    /// Removes every member of one set from another.
    SubtractSet,
    /// Adds up ints.
    Sum,
    /// Adds up floats.
    SumFloats,
    /// Substring search and counting by character index.
    TextCount,
    TextFind,
    TextIndex,
    TextRfind,
    TextRindex,
    /// Slices characters from a text.
    TextSlice,
    TextSliceStep,
    /// An integer sum as the terms arrive.
    Total,
    /// A compensated sum as the terms arrive.
    TotalFloats,
    /// Moves all items into an empty list.
    MoveAll,
    /// Lets two items of a list change places.
    Swap,
    /// Gives a thing itself out of the pointer that everybody shares.
    TakeShared,
    /// Makes bytes of ints.
    ToBytes,
    /// Gives a float without what is behind its point.
    Whole,
    /// Gives the pieces of a text between its space.
    Words,
    /// Writes a text to an open file, or a whole file.
    Write,
    WriteText,
    /// Fills up a number with zeros.
    Zeros,
    /// Goes on through a dict or a set, or stops because entries came or went.
    Unchanged,
    /// An object that is only lent: among the items of a list, to compare it, or as a key.
    Among,
    Seen,
    SeenKey,
}

impl Helper {
    /// Whether it takes a value of any type, where others take a slice.
    pub fn takes_any(self) -> bool {
        matches!(self, Helper::Repr | Helper::Hash | Helper::HashOwn | Helper::Check)
    }

    /// The helpers that this one needs.
    pub fn needs(self) -> &'static [Helper] {
        use Helper::*;
        match self {
            SplitSpace | SplitN => &[Words],
            TextIndex => &[TextFind],
            TextRindex => &[TextRfind],
            BytesIndex => &[BytesFind],
            SliceStep | SliceSet | SliceDel | TextSliceStep => &[SliceIndices],

            ShownBigInt => &[Shown, ReprBigInt],
            ShownShared => &[Shown, ReprShared],
            ReprBigInt | Check => &[Repr],
            ParseBigInt | ParseFloat | ParseInt => &[ParseError, Strip],
            Decode => &[ParseError],

            ReprBool => &[Repr, BoolText],
            ReprFloat | ReprFloat32 => &[Repr, FloatText],
            ReprBox | ReprBytes | ReprDict | ReprInt | ReprList | ReprNone | ReprOption
            | ReprSet | ReprRound | ReprShared | ReprSized | ReprStr | ReprTuple | ReprWritten => {
                &[Repr]
            }
            Shown => &[Repr, ReprInt, ReprFloat, ReprBool, ReprStr, ReprList, ReprOption],
            _ => &[],
        }
    }
}
