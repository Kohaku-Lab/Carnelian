//! The types of the language.

use std::fmt;

use crate::types::Foreign;

/// What a value is.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Type {
    Int,
    Float,
    Bool,
    Str,
    List(Box<Type>),
    /// Keys and their values.
    Dict(Box<Type>, Box<Type>),
    /// A class of the program, by its name.
    Class(String),
    /// A type of a Rust crate.
    Rust(Box<Foreign>),
    /// A value of this type, or `None`.
    Maybe(Box<Type>),
    /// What a function gives that gives nothing.
    #[default]
    None,
    /// The type of something that is wrong already. It fits everywhere.
    Broken,
}

impl Type {
    /// The names of all types that no program has to declare.
    pub const NAMES: [&'static str; 7] = ["int", "float", "bool", "str", "list", "dict", "None"];

    /// The type with this name, if it stands alone without brackets.
    pub fn named(name: &str) -> Option<Type> {
        match name {
            "int" => Some(Type::Int),
            "float" => Some(Type::Float),
            "bool" => Some(Type::Bool),
            "str" => Some(Type::Str),
            "None" => Some(Type::None),
            _ => None,
        }
    }

    /// This type, or `None` beside it.
    pub fn or_none(self) -> Type {
        match self {
            Type::Maybe(_) | Type::Broken => self,
            ty => Type::Maybe(Box::new(ty)),
        }
    }

    /// The type of a value that is not `None`.
    pub fn bare(&self) -> &Type {
        match self {
            Type::Maybe(inner) => inner,
            ty => ty,
        }
    }

    /// The type of a crate that this is, or may be beside `None`.
    pub fn foreign(&self) -> Option<&Foreign> {
        match self.bare() {
            Type::Rust(one) => Some(one),
            _ => None,
        }
    }

    /// The first type of a crate in it for which `is_it` holds.
    pub fn foreign_in(&self, is_it: fn(&Foreign) -> bool) -> Option<&Foreign> {
        match self {
            Type::Rust(one) => Some(&**one).filter(|one| is_it(one)),
            Type::List(inner) | Type::Maybe(inner) => inner.foreign_in(is_it),
            Type::Dict(_, value) => value.foreign_in(is_it),
            _ => None,
        }
    }

    /// Whether a value of type `given` may stand where this type is wanted.
    pub fn takes(&self, given: &Type) -> bool {
        match (self, given) {
            (Type::Broken, _) | (_, Type::Broken) => true,
            (Type::List(wanted), Type::List(given)) => wanted.takes(given),
            (Type::Dict(key, value), Type::Dict(given_key, given)) => {
                key.takes(given_key) && value.takes(given)
            }
            (Type::Maybe(wanted), Type::Maybe(given)) => wanted.takes(given),
            _ => self == given,
        }
    }

    /// Whether arithmetic works with it.
    pub fn is_number(&self) -> bool {
        matches!(self, Type::Int | Type::Float | Type::Broken)
    }

    /// Whether two of them can be put in order.
    pub fn has_order(&self) -> bool {
        self.is_number() || matches!(self, Type::Bool | Type::Str)
    }

    /// Whether a value can change while it stays the same one.
    pub fn can_change(&self) -> bool {
        matches!(self.bare(), Type::List(_) | Type::Dict(..) | Type::Class(_))
    }

    /// Whether it can be the key of a dict.
    pub fn is_key(&self) -> bool {
        matches!(self, Type::Int | Type::Bool | Type::Str | Type::Broken)
    }

    /// Whether it has a text that everybody writes the same way.
    pub fn has_text(&self) -> bool {
        matches!(self, Type::Int | Type::Float | Type::Bool | Type::Str | Type::Broken)
    }

    /// Whether a value is so small that using it twice costs nothing.
    pub fn is_plain(&self) -> bool {
        !matches!(self.bare(), Type::Str | Type::Rust(_)) && !self.can_change()
    }
}

impl fmt::Display for Type {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Int => out.write_str("int"),
            Type::Float => out.write_str("float"),
            Type::Bool => out.write_str("bool"),
            Type::Str => out.write_str("str"),

            Type::List(item) => write!(out, "list[{item}]"),
            Type::Dict(key, value) => write!(out, "dict[{key}, {value}]"),
            Type::Class(name) => out.write_str(name),
            Type::Rust(one) => out.write_str(one.name()),
            Type::Maybe(inner) => write!(out, "{inner} | None"),

            Type::None => out.write_str("None"),
            Type::Broken => out.write_str("?"),
        }
    }
}
