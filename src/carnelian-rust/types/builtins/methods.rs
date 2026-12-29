//! Methods of the language.

use crate::types::Type;

/// A method that no program has to declare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// `xs.append(x)`
    Append,
    /// `xs.clear()`
    Clear,
    /// `xs.copy()`, `d.copy()`, `s.copy()`
    Copy,
    /// `xs.extend(ys)`
    Extend,
    /// `xs.insert(at, x)`
    Insert,
    /// `xs.pop()`, `xs.pop(at)`, `d.pop(key)`
    Pop,
    /// `xs.reverse()`
    Reverse,
    /// `xs.sort(key=..., reverse=...)`
    Sort,

    /// `d.get(key, default)`
    Get,
    /// `d.items()`
    Items,
    /// `d.keys()`
    Keys,
    /// `d.values()`
    Values,

    /// `s.add(x)`
    Add,
    /// `s.discard(x)`
    Discard,
    /// `s.remove(x)`
    Remove,
    /// `s.update(xs)`
    Update,

    /// `data.decode()`
    Decode,
    /// `data.hex()`
    Hex,

    /// `text.encode()`
    Encode,
    /// `text.capitalize()`
    Capitalize,
    /// `text.center(width, fill)`
    Center,
    /// `text.chars()`
    Chars,
    /// `text.count(sub, start, end)` / `xs.count(x)`
    Count,
    /// `text.endswith(end)`
    EndsWith,
    /// `text.find(sub, start, end)`
    Find,
    /// `text.index(sub, start, end)` / `xs.index(x)`
    Index,
    /// `text.isalpha()`
    IsAlpha,
    /// `text.isdigit()`
    IsDigit,
    /// `text.isspace()`
    IsSpace,
    /// `text.join(texts)`
    Join,
    /// `text.ljust(width, fill)`
    Ljust,
    /// `text.lower()`
    Lower,
    /// `text.removeprefix(prefix)`
    RemovePrefix,
    /// `text.removesuffix(suffix)`
    RemoveSuffix,
    /// `text.replace(old, new)`
    Replace,
    /// `text.rjust(width, fill)`
    Rjust,
    /// `text.split()`, `text.split(between)`
    Split,
    /// `text.splitlines(keepends)`
    SplitLines,
    /// `text.startswith(start)`
    StartsWith,
    /// `text.strip()`
    Strip,
    /// `text.title()`
    Title,
    /// `text.upper()`
    Upper,
    /// `text.zfill(width)`
    Zfill,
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
const OF_DICTS: [(&str, Method); 6] = [
    ("clear", Method::Clear),
    ("get", Method::Get),
    ("items", Method::Items),
    ("keys", Method::Keys),
    ("pop", Method::Pop),
    ("values", Method::Values),
];

/// The methods of a set.
const OF_SETS: [(&str, Method); 5] = [
    ("add", Method::Add),
    ("clear", Method::Clear),
    ("discard", Method::Discard),
    ("remove", Method::Remove),
    ("update", Method::Update),
];

/// The methods of bytes.
const OF_BYTES: [(&str, Method); 2] = [("decode", Method::Decode), ("hex", Method::Hex)];

/// The methods of a text.
const OF_TEXTS: [(&str, Method); 25] = [
    ("capitalize", Method::Capitalize),
    ("center", Method::Center),
    ("chars", Method::Chars),
    ("count", Method::Count),
    ("encode", Method::Encode),
    ("endswith", Method::EndsWith),
    ("find", Method::Find),
    ("index", Method::Index),
    ("isalpha", Method::IsAlpha),
    ("isdigit", Method::IsDigit),
    ("isspace", Method::IsSpace),
    ("join", Method::Join),
    ("ljust", Method::Ljust),
    ("lower", Method::Lower),
    ("removeprefix", Method::RemovePrefix),
    ("removesuffix", Method::RemoveSuffix),
    ("replace", Method::Replace),
    ("rjust", Method::Rjust),
    ("split", Method::Split),
    ("splitlines", Method::SplitLines),
    ("startswith", Method::StartsWith),
    ("strip", Method::Strip),
    ("title", Method::Title),
    ("upper", Method::Upper),
    ("zfill", Method::Zfill),
];

impl Method {
    /// All methods of a type, by their names.
    pub fn of(ty: &Type) -> &'static [(&'static str, Method)] {
        match ty {
            Type::List(_) => &OF_LISTS,
            Type::Dict(..) => &OF_DICTS,
            Type::Str => &OF_TEXTS,
            Type::Set(_) => &OF_SETS,
            Type::Bytes => &OF_BYTES,
            _ => &[],
        }
    }

    /// The method of a type with this name.
    pub fn named(ty: &Type, name: &str) -> Option<Method> {
        Method::of(ty).iter().find(|(one, _)| *one == name).map(|(_, method)| *method)
    }

    /// Whether it changes what it is called on.
    pub fn changes(self) -> bool {
        let is_of_a_set = matches!(self, Method::Add | Method::Discard | Method::Remove);
        let is_of_a_list = matches!(self, Method::Append | Method::Extend | Method::Insert);

        let is_of_both = matches!(self, Method::Clear | Method::Pop | Method::Update);
        is_of_a_set || is_of_a_list || is_of_both || matches!(self, Method::Reverse | Method::Sort)
    }

    /// Whether it gives something that can only be gone through.
    pub fn is_source(self) -> bool {
        matches!(self, Method::Items | Method::Keys | Method::Values)
    }
}
