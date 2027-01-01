//! The methods that lists, dicts and sets do not have.

/// Those that lists do not have.
macro_rules! not_of_lists {
    () => {
        Method::Get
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
            | Method::SymmetricDifference
            | Method::SymmetricDifferenceUpdate
            | Method::Union
            | Method::Update
            | Method::Decode
            | Method::Hex
            | Method::BitCount
            | Method::BitLength
            | Method::IsInteger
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
pub(in crate::contracts::builtins) use not_of_lists;

/// Those that dicts do not have.
macro_rules! not_of_dicts {
    () => {
        Method::Append
            | Method::Extend
            | Method::Insert
            | Method::Reverse
            | Method::Sort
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
            | Method::Decode
            | Method::Hex
            | Method::BitCount
            | Method::BitLength
            | Method::IsInteger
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
            | Method::Count
            | Method::Find
            | Method::Rfind
            | Method::Index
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
pub(in crate::contracts::builtins) use not_of_dicts;

/// Those that sets do not have.
macro_rules! not_of_sets {
    () => {
        Method::Append
            | Method::Extend
            | Method::Insert
            | Method::Reverse
            | Method::Sort
            | Method::Get
            | Method::Items
            | Method::Keys
            | Method::PopOptional
            | Method::PopItem
            | Method::SetDefault
            | Method::Values
            | Method::Decode
            | Method::Hex
            | Method::BitCount
            | Method::BitLength
            | Method::IsInteger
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
            | Method::Count
            | Method::Find
            | Method::Rfind
            | Method::Index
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
pub(in crate::contracts::builtins) use not_of_sets;
