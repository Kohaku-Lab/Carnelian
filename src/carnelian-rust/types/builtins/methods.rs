//! Methods of the language.

use crate::types::Type;

/// A method that no program has to declare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// List methods: `append`, `clear`, `copy`, `extend`, `insert`, `pop`, `reverse`, `sort`.
    Append,
    Clear,
    Copy,
    Extend,
    Insert,
    Pop,
    Reverse,
    Sort,

    /// Dict methods: `get`, `items`, `keys`, `popitem`, `setdefault`, `values`.
    Get,
    Items,
    Keys,
    PopItem,
    SetDefault,
    Values,

    /// Set methods.
    Add,
    Difference,
    DifferenceUpdate,
    Discard,
    Intersection,
    IntersectionUpdate,
    IsDisjoint,
    IsSubset,
    IsSuperset,
    Remove,
    SymmetricDifference,
    SymmetricDifferenceUpdate,
    Union,
    Update,

    /// `data.decode()`
    Decode,
    /// `data.hex()`
    Hex,
    /// `n.bit_count()`, `n.bit_length()`, `x.is_integer()`
    BitCount,
    BitLength,
    IsInteger,

    /// `text.encode()`
    Encode,
    /// `text.capitalize()`, `casefold()`, `swapcase()`, `title()`, `lower()`, `upper()`
    Capitalize,
    Casefold,
    Swapcase,
    Title,
    Lower,
    Upper,
    /// `text.center()`, `expandtabs()`, `ljust()`, `rjust()`, `zfill()`
    Center,
    ExpandTabs,
    Ljust,
    Rjust,
    Zfill,
    /// `text.chars()`, `join()`, `replace()`
    Chars,
    Join,
    Replace,
    /// `text.count()`, `find()`, `rfind()`, `index()`, `rindex()`
    Count,
    Find,
    Rfind,
    Index,
    Rindex,
    /// `text.startswith()`, `endswith()`, `removeprefix()`, `removesuffix()`
    StartsWith,
    EndsWith,
    RemovePrefix,
    RemoveSuffix,
    /// `text.isalnum()`, `isalpha()`, `isascii()`, `isdigit()`, `islower()`, `isspace()`, `isupper()`
    IsAlnum,
    IsAlpha,
    IsAscii,
    IsDigit,
    IsLower,
    IsSpace,
    IsUpper,
    /// `text.partition()`, `rpartition()`, `split()`, `rsplit()`, `splitlines()`
    Partition,
    Rpartition,
    Split,
    Rsplit,
    SplitLines,
    /// `text.strip()`, `lstrip()`, `rstrip()`
    Strip,
    Lstrip,
    Rstrip,
}

/// The methods of a list.
const OF_LISTS: [(&str, Method); 11] = [
    ("append", Method::Append),
    ("clear", Method::Clear),
    ("copy", Method::Copy),
    ("count", Method::Count),
    ("extend", Method::Extend),
    ("index", Method::Index),
    ("insert", Method::Insert),
    ("pop", Method::Pop),
    ("remove", Method::Remove),
    ("reverse", Method::Reverse),
    ("sort", Method::Sort),
];

/// The methods of a dict.
const OF_DICTS: [(&str, Method); 10] = [
    ("clear", Method::Clear),
    ("copy", Method::Copy),
    ("get", Method::Get),
    ("items", Method::Items),
    ("keys", Method::Keys),
    ("pop", Method::Pop),
    ("popitem", Method::PopItem),
    ("setdefault", Method::SetDefault),
    ("update", Method::Update),
    ("values", Method::Values),
];

/// The methods of a set.
const OF_SETS: [(&str, Method); 17] = [
    ("add", Method::Add),
    ("clear", Method::Clear),
    ("copy", Method::Copy),
    ("difference", Method::Difference),
    ("difference_update", Method::DifferenceUpdate),
    ("discard", Method::Discard),
    ("intersection", Method::Intersection),
    ("intersection_update", Method::IntersectionUpdate),
    ("isdisjoint", Method::IsDisjoint),
    ("issubset", Method::IsSubset),
    ("issuperset", Method::IsSuperset),
    ("pop", Method::Pop),
    ("remove", Method::Remove),
    ("symmetric_difference", Method::SymmetricDifference),
    ("symmetric_difference_update", Method::SymmetricDifferenceUpdate),
    ("union", Method::Union),
    ("update", Method::Update),
];

/// The methods of bytes.
const OF_BYTES: [(&str, Method); 23] = [
    ("count", Method::Count),
    ("decode", Method::Decode),
    ("endswith", Method::EndsWith),
    ("find", Method::Find),
    ("hex", Method::Hex),
    ("index", Method::Index),
    ("isdigit", Method::IsDigit),
    ("isspace", Method::IsSpace),
    ("join", Method::Join),
    ("lower", Method::Lower),
    ("lstrip", Method::Lstrip),
    ("partition", Method::Partition),
    ("removeprefix", Method::RemovePrefix),
    ("removesuffix", Method::RemoveSuffix),
    ("replace", Method::Replace),
    ("rfind", Method::Rfind),
    ("rindex", Method::Rindex),
    ("rstrip", Method::Rstrip),
    ("split", Method::Split),
    ("splitlines", Method::SplitLines),
    ("startswith", Method::StartsWith),
    ("strip", Method::Strip),
    ("upper", Method::Upper),
];

/// The methods of a text.
const OF_TEXTS: [(&str, Method); 39] = [
    ("capitalize", Method::Capitalize),
    ("casefold", Method::Casefold),
    ("center", Method::Center),
    ("chars", Method::Chars),
    ("count", Method::Count),
    ("encode", Method::Encode),
    ("endswith", Method::EndsWith),
    ("expandtabs", Method::ExpandTabs),
    ("find", Method::Find),
    ("index", Method::Index),
    ("isalnum", Method::IsAlnum),
    ("isalpha", Method::IsAlpha),
    ("isascii", Method::IsAscii),
    ("isdigit", Method::IsDigit),
    ("islower", Method::IsLower),
    ("isspace", Method::IsSpace),
    ("isupper", Method::IsUpper),
    ("join", Method::Join),
    ("ljust", Method::Ljust),
    ("lower", Method::Lower),
    ("lstrip", Method::Lstrip),
    ("partition", Method::Partition),
    ("removeprefix", Method::RemovePrefix),
    ("removesuffix", Method::RemoveSuffix),
    ("replace", Method::Replace),
    ("rfind", Method::Rfind),
    ("rindex", Method::Rindex),
    ("rjust", Method::Rjust),
    ("rpartition", Method::Rpartition),
    ("rsplit", Method::Rsplit),
    ("rstrip", Method::Rstrip),
    ("split", Method::Split),
    ("splitlines", Method::SplitLines),
    ("startswith", Method::StartsWith),
    ("strip", Method::Strip),
    ("swapcase", Method::Swapcase),
    ("title", Method::Title),
    ("upper", Method::Upper),
    ("zfill", Method::Zfill),
];

/// The methods of an integer.
const OF_INTS: [(&str, Method); 2] =
    [("bit_count", Method::BitCount), ("bit_length", Method::BitLength)];

/// The methods of a float.
const OF_FLOATS: [(&str, Method); 1] = [("is_integer", Method::IsInteger)];

/// The methods of a homogeneous tuple.
const OF_TUPLES: [(&str, Method); 2] = [("count", Method::Count), ("index", Method::Index)];

impl Method {
    /// All methods of a type, by their names.
    pub fn of(ty: &Type) -> &'static [(&'static str, Method)] {
        match ty {
            Type::List(_) => &OF_LISTS,
            Type::Dict(..) => &OF_DICTS,
            Type::Str => &OF_TEXTS,
            Type::Set(_) => &OF_SETS,
            Type::Bytes => &OF_BYTES,

            Type::Int => &OF_INTS,
            Type::Float => &OF_FLOATS,
            Type::Tuple(parts) if !parts.is_empty() && parts.iter().all(|one| one == &parts[0]) => {
                &OF_TUPLES
            }
            _ => &[],
        }
    }

    /// The method of a type with this name.
    pub fn named(ty: &Type, name: &str) -> Option<Method> {
        Method::of(ty).iter().find(|(one, _)| *one == name).map(|(_, method)| *method)
    }

    /// Whether it changes what it is called on.
    pub fn changes(self) -> bool {
        let is_of_a_set = matches!(
            self,
            Method::Add
                | Method::Discard
                | Method::Remove
                | Method::IntersectionUpdate
                | Method::DifferenceUpdate
                | Method::SymmetricDifferenceUpdate
        );
        let is_of_a_list = matches!(self, Method::Append | Method::Extend | Method::Insert);
        let is_of_a_dict = matches!(self, Method::PopItem | Method::SetDefault);

        let is_of_both = matches!(self, Method::Clear | Method::Pop | Method::Update);
        is_of_a_set
            || is_of_a_list
            || is_of_a_dict
            || is_of_both
            || matches!(self, Method::Reverse | Method::Sort)
    }

    /// Whether it gives something that can only be gone through.
    pub fn is_source(self) -> bool {
        matches!(self, Method::Items | Method::Keys | Method::Values)
    }
}
