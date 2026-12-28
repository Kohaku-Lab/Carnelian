//! The functions, methods and errors that no program has to declare.

use crate::types::Type;

/// The errors of the language.
pub const ERRORS: [&str; 2] = ["IoError", "ParseError"];

/// A function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Function {
    /// `float(x)`
    Float,
    /// `int(x)`
    Int,
    /// `len(xs)`
    Len,
    /// `read_text(path)`
    ReadText,
    /// `write_text(path, text)`
    WriteText,
}

impl Function {
    /// All of them, by their names.
    pub const ALL: [(&'static str, Function); 5] = [
        ("float", Function::Float),
        ("int", Function::Int),
        ("len", Function::Len),
        ("read_text", Function::ReadText),
        ("write_text", Function::WriteText),
    ];

    /// The one with this name.
    pub fn named(name: &str) -> Option<Function> {
        Function::ALL.iter().find(|(one, _)| *one == name).map(|(_, function)| *function)
    }

    /// Its name.
    pub fn name(self) -> &'static str {
        Function::ALL.iter().find(|(_, one)| *one == self).map_or("", |(name, _)| name)
    }
}

/// A method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// `xs.sort(key=..., reverse=...)`
    Sort,
    /// `text.strip()`
    Strip,
}

impl Method {
    /// All methods of a type, by their names.
    pub fn of(ty: &Type) -> &'static [(&'static str, Method)] {
        match ty {
            Type::List(_) => &[("sort", Method::Sort)],
            Type::Str => &[("strip", Method::Strip)],
            _ => &[],
        }
    }

    /// The method of a type with this name.
    pub fn named(ty: &Type, name: &str) -> Option<Method> {
        Method::of(ty).iter().find(|(one, _)| *one == name).map(|(_, method)| *method)
    }
}
