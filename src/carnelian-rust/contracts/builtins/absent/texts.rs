//! The methods that texts, bytes and numbers do not have, and the two halves of those of a text.

/// Those that bytes do not have.
macro_rules! not_of_bytes {
    () => {
        Method::Append
            | Method::Clear
            | Method::Copy
            | Method::Extend
            | Method::Insert
            | Method::Pop
            | Method::Reverse
            | Method::Sort
            | Method::Get
            | Method::Items
            | Method::Keys
            | Method::PopOptional
            | Method::PopItem
            | Method::SetDefault
            | Method::Values
            | Method::Add
            | Method::Difference
            | Method::DifferenceUpdate
            | Method::Discard
            | Method::Intersection
            | Method::IntersectionUpdate
            | Method::IsDisjoint
            | Method::IsSubset
            | Method::IsSuperset
            | Method::Remove
            | Method::SymmetricDifference
            | Method::SymmetricDifferenceUpdate
            | Method::Union
            | Method::Update
            | Method::BitCount
            | Method::BitLength
            | Method::IsInteger
            | Method::Encode
            | Method::Capitalize
            | Method::Casefold
            | Method::Swapcase
            | Method::Title
            | Method::Center
            | Method::ExpandTabs
            | Method::Ljust
            | Method::Rjust
            | Method::Zfill
            | Method::Chars
            | Method::IsAlnum
            | Method::IsAlpha
            | Method::IsAscii
            | Method::IsLower
            | Method::IsUpper
            | Method::Rpartition
            | Method::Rsplit
    };
}
pub(in crate::contracts::builtins) use not_of_bytes;

/// Those that texts do not have.
macro_rules! not_of_texts {
    () => {
        Method::Append
            | Method::Clear
            | Method::Copy
            | Method::Extend
            | Method::Insert
            | Method::Pop
            | Method::Reverse
            | Method::Sort
            | Method::Get
            | Method::Items
            | Method::Keys
            | Method::PopOptional
            | Method::PopItem
            | Method::SetDefault
            | Method::Values
            | Method::Add
            | Method::Difference
            | Method::DifferenceUpdate
            | Method::Discard
            | Method::Intersection
            | Method::IntersectionUpdate
            | Method::IsDisjoint
            | Method::IsSubset
            | Method::IsSuperset
            | Method::Remove
            | Method::SymmetricDifference
            | Method::SymmetricDifferenceUpdate
            | Method::Union
            | Method::Update
            | Method::Decode
            | Method::Hex
            | Method::BitCount
            | Method::BitLength
            | Method::IsInteger
    };
}
pub(in crate::contracts::builtins) use not_of_texts;

/// Those that no number and no tuple has.
macro_rules! not_of_numbers {
    () => {
        Method::Append
            | Method::Clear
            | Method::Copy
            | Method::Extend
            | Method::Insert
            | Method::Pop
            | Method::Reverse
            | Method::Sort
            | Method::Get
            | Method::Items
            | Method::Keys
            | Method::PopOptional
            | Method::PopItem
            | Method::SetDefault
            | Method::Values
            | Method::Add
            | Method::Difference
            | Method::DifferenceUpdate
            | Method::Discard
            | Method::Intersection
            | Method::IntersectionUpdate
            | Method::IsDisjoint
            | Method::IsSubset
            | Method::IsSuperset
            | Method::Remove
            | Method::SymmetricDifference
            | Method::SymmetricDifferenceUpdate
            | Method::Union
            | Method::Update
            | Method::Decode
            | Method::Hex
            | Method::Encode
            | Method::Capitalize
            | Method::Casefold
            | Method::Swapcase
            | Method::Title
            | Method::Lower
            | Method::Upper
            | Method::Center
            | Method::ExpandTabs
            | Method::Ljust
            | Method::Rjust
            | Method::Zfill
            | Method::Chars
            | Method::Join
            | Method::Replace
            | Method::Find
            | Method::Rfind
            | Method::Rindex
            | Method::StartsWith
            | Method::EndsWith
            | Method::RemovePrefix
            | Method::RemoveSuffix
            | Method::IsAlnum
            | Method::IsAlpha
            | Method::IsAscii
            | Method::IsDigit
            | Method::IsLower
            | Method::IsSpace
            | Method::IsUpper
            | Method::Partition
            | Method::Rpartition
            | Method::Split
            | Method::Rsplit
            | Method::SplitLines
            | Method::Strip
            | Method::Lstrip
            | Method::Rstrip
    };
}
pub(in crate::contracts::builtins) use not_of_numbers;

/// Those of a text that give one text, or ask where something is in it.
macro_rules! one_text {
    () => {
        Method::Lower
            | Method::Upper
            | Method::Title
            | Method::Capitalize
            | Method::Casefold
            | Method::Swapcase
            | Method::Replace
            | Method::Ljust
            | Method::Rjust
            | Method::Center
            | Method::Zfill
            | Method::ExpandTabs
            | Method::StartsWith
            | Method::EndsWith
            | Method::Find
            | Method::Rfind
            | Method::Index
            | Method::Rindex
            | Method::Count
    };
}
pub(in crate::contracts::builtins) use one_text;

/// Those that cut a text, put texts together, or ask what a text is made of.
macro_rules! parts_of_a_text {
    () => {
        Method::Chars
            | Method::Encode
            | Method::IsAlnum
            | Method::IsAlpha
            | Method::IsAscii
            | Method::IsDigit
            | Method::IsLower
            | Method::IsSpace
            | Method::IsUpper
            | Method::Join
            | Method::Lstrip
            | Method::Partition
            | Method::RemovePrefix
            | Method::RemoveSuffix
            | Method::Rpartition
            | Method::Rsplit
            | Method::Rstrip
            | Method::Split
            | Method::SplitLines
            | Method::Strip
    };
}
pub(in crate::contracts::builtins) use parts_of_a_text;
