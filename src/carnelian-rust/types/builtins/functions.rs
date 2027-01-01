//! Functions of the language.

/// A function that no program has to declare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Function {
    /// `abs(x)`
    Abs,
    /// `all(xs)`
    All,
    /// `any(xs)`
    Any,
    /// An integer as text with a base prefix: `bin`, `oct` or `hex`.
    Base(char),
    /// `bool(x)`
    Bool,
    /// `bytes(xs)`
    Bytes,
    /// `chr(n)`
    Chr,
    /// `clone(x)`
    Clone,
    /// `dict(pairs)`
    Dict,
    /// `dict.fromkeys(keys, value)`
    FromKeys,
    /// `divmod(a, b)`
    Divmod,
    /// `enumerate(xs)`
    Enumerate,
    /// `filter(test, xs)`
    Filter,
    /// `float(x)`
    Float,
    /// `hash(x)`
    Hash,
    /// `input(prompt)`
    Input,
    /// `bigint(x)`
    BigInt,
    /// `int(x)`
    Int,
    /// `isinstance(value, Type)`
    IsInstance,
    /// `len(xs)`
    Len,
    /// `list(xs)`
    List,
    /// `map(f, xs)`
    Map,
    /// `max(a, b)`, `max(xs)`
    Max,
    /// A `clone(x)` where something in `x` may lead back to `x`.
    CloneRound,
    /// The same for an object that may be of a class below that of its type.
    CloneKind,
    /// `min(a, b)`, `min(xs)`
    Min,
    /// `ord(character)`
    Ord,
    /// `pow(a, b)`
    Pow,
    /// `print(a, b)`
    Print,
    /// A print with explicit options; true when the line end comes before the separator.
    PrintWith(bool),
    /// `range(from, to, step)`
    Range,
    /// The direct membership test, not a call a program can name.
    InRange { big: bool },
    /// `read_bytes(path)`
    ReadBytes,
    /// `read_text(path)`
    ReadText,
    /// `repr(x)`
    Repr,
    /// `reversed(xs)`
    Reversed,
    /// `round(x)`
    Round,
    /// `set(xs)`
    Set,
    /// `sorted(xs, key=..., reverse=...)`
    Sorted,
    /// `str(x)`
    Str,
    /// `sum(xs)`
    Sum,
    /// `write_bytes(path, data)`
    WriteBytes,
    /// `write_text(path, text)`
    WriteText,
    /// `zip(xs, ys)`
    Zip,
}

impl Function {
    /// Whether it gives a copy of something with all that it holds.
    pub fn is_clone(self) -> bool {
        matches!(self, Self::Clone | Self::CloneRound | Self::CloneKind)
    }

    /// All of them, by their names.
    pub const ALL: [(&'static str, Function); 41] = [
        ("abs", Function::Abs),
        ("all", Function::All),
        ("any", Function::Any),
        ("bigint", Function::BigInt),
        ("bin", Function::Base('b')),
        ("bool", Function::Bool),
        ("bytes", Function::Bytes),
        ("chr", Function::Chr),
        ("clone", Function::Clone),
        ("dict", Function::Dict),
        ("divmod", Function::Divmod),
        ("enumerate", Function::Enumerate),
        ("filter", Function::Filter),
        ("float", Function::Float),
        ("hash", Function::Hash),
        ("hex", Function::Base('x')),
        ("input", Function::Input),
        ("int", Function::Int),
        ("isinstance", Function::IsInstance),
        ("len", Function::Len),
        ("list", Function::List),
        ("map", Function::Map),
        ("max", Function::Max),
        ("min", Function::Min),
        ("oct", Function::Base('o')),
        ("ord", Function::Ord),
        ("pow", Function::Pow),
        ("print", Function::Print),
        ("range", Function::Range),
        ("read_bytes", Function::ReadBytes),
        ("read_text", Function::ReadText),
        ("repr", Function::Repr),
        ("reversed", Function::Reversed),
        ("round", Function::Round),
        ("set", Function::Set),
        ("sorted", Function::Sorted),
        ("str", Function::Str),
        ("sum", Function::Sum),
        ("write_bytes", Function::WriteBytes),
        ("write_text", Function::WriteText),
        ("zip", Function::Zip),
    ];

    /// The one with this name.
    pub fn named(name: &str) -> Option<Function> {
        Function::ALL.iter().find(|(one, _)| *one == name).map(|(_, function)| *function)
    }

    /// Its name.
    pub fn name(self) -> &'static str {
        Function::ALL.iter().find(|(_, one)| *one == self).map_or("", |(name, _)| name)
    }

    /// Whether it gives something that can only be gone through.
    pub fn is_source(self) -> bool {
        matches!(
            self,
            Function::Enumerate
                | Function::Range
                | Function::Reversed
                | Function::Zip
                | Function::Map
                | Function::Filter
        )
    }
}
