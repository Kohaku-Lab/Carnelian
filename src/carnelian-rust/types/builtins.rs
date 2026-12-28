//! The functions and methods that no program has to declare.

use crate::types::Type;

/// A function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Function {
    /// `len(xs)`
    Len,
}

impl Function {
    /// The names of all of them.
    pub const NAMES: [&'static str; 1] = ["len"];

    /// The one with this name.
    pub fn named(name: &str) -> Option<Function> {
        (name == "len").then_some(Function::Len)
    }
}

/// A method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// `xs.sort(key=..., reverse=...)`
    Sort,
}

impl Method {
    /// The names of all methods of a type.
    pub fn names(of: &Type) -> &'static [&'static str] {
        match of {
            Type::List(_) => &["sort"],
            _ => &[],
        }
    }

    /// The method of a type with this name.
    pub fn named(of: &Type, name: &str) -> Option<Method> {
        (Method::names(of).contains(&name)).then_some(Method::Sort)
    }
}
