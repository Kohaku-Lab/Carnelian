//! Methods of the language.

use crate::types::Type;

/// A method that no program has to declare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// `xs.append(x)`
    Append,
    /// `xs.clear()`
    Clear,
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
    /// `text.chars()`
    Chars,
    /// `text.endswith(end)`
    EndsWith,
    /// `text.join(texts)`
    Join,
    /// `text.lower()`
    Lower,
    /// `text.replace(old, new)`
    Replace,
    /// `text.split()`, `text.split(between)`
    Split,
    /// `text.startswith(start)`
    StartsWith,
    /// `text.strip()`
    Strip,
    /// `text.upper()`
    Upper,
}

/// The methods of a list.
const OF_LISTS: [(&str, Method); 7] = [
    ("append", Method::Append),
    ("clear", Method::Clear),
    ("extend", Method::Extend),
    ("insert", Method::Insert),
    ("pop", Method::Pop),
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
const OF_TEXTS: [(&str, Method); 10] = [
    ("chars", Method::Chars),
    ("encode", Method::Encode),
    ("endswith", Method::EndsWith),
    ("join", Method::Join),
    ("lower", Method::Lower),
    ("replace", Method::Replace),
    ("split", Method::Split),
    ("startswith", Method::StartsWith),
    ("strip", Method::Strip),
    ("upper", Method::Upper),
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
