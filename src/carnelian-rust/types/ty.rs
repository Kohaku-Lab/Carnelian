//! The types of the language.

use std::fmt;

/// What a value is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Type {
    Int,
    /// What a function gives that gives nothing.
    None,
    /// The type of something that is wrong already. It fits everywhere.
    Broken,
}

impl Type {
    /// The names of all types a program can write.
    pub const NAMES: [&'static str; 2] = ["int", "None"];

    /// The type with this name.
    pub fn named(name: &str) -> Option<Type> {
        match name {
            "int" => Some(Type::Int),
            "None" => Some(Type::None),
            _ => None,
        }
    }

    /// Whether a value of type `given` may stand where this type is wanted.
    pub fn takes(&self, given: &Type) -> bool {
        self == given || *self == Type::Broken || *given == Type::Broken
    }
}

impl fmt::Display for Type {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Type::Int => "int",
            Type::None => "None",
            Type::Broken => "?",
        })
    }
}
