//! The types of the language.

use std::fmt;

use crate::types::{short, Foreign, Named, Signature, Size, TypeParam};

/// What a value is.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Type {
    Int,
    BigInt,
    Float,
    Bool,
    Str,
    Bytes,
    /// A number that has only so much room. It is an int or a float again when something is worked out.
    Sized(Size),
    /// A scalar with an identity of its own, and the type of the value inside.
    Distinct(String, Box<Type>),
    List(Box<Type>),
    Set(Box<Type>),
    /// Several values side by side, each of its own type.
    Tuple(Vec<Type>),
    /// Keys and their values.
    Dict(Box<Type>, Box<Type>),
    /// A class of the program, by its name, with the types in its brackets.
    Class(String, Vec<Type>),
    /// An enum of the program.
    Enum(Box<Named>),
    /// A type that is chosen where the function or the class at hand is used.
    Param(Box<TypeParam>),
    /// Something that has a trait, or is of a class or a kind of it. It is known by that name.
    /// The other part says whether that is a class.
    Any(String, bool),
    /// A function that is a value.
    Function(Box<Signature>),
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
    pub const NAMES: [&'static str; 20] = [
        "int", "bigint", "float", "bool", "str", "bytes", "list", "dict", "set", "tuple", "None",
        "i8", "i16", "i32", "u8", "u16", "u32", "u64", "usize", "f32",
    ];

    /// The type with this name, if it stands alone without brackets.
    pub fn named(name: &str) -> Option<Type> {
        match name {
            "int" => Some(Type::Int),
            "bigint" => Some(Type::BigInt),
            "float" => Some(Type::Float),
            "bool" => Some(Type::Bool),
            "str" => Some(Type::Str),
            "bytes" => Some(Type::Bytes),
            "None" => Some(Type::None),
            name => Size::named(name).map(Type::Sized),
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

    /// The name of the class or the enum that this is.
    pub fn key(&self) -> Option<&str> {
        match self {
            Type::Class(name, _) | Type::Any(name, _) | Type::Distinct(name, _) => Some(name),
            Type::Enum(one) => Some(&one.name),
            _ => None,
        }
    }

    /// Whether this is such a type, or one of those that it is written with.
    pub fn has(&self, is_it: &dyn Fn(&Type) -> bool) -> bool {
        let is_inside = match self {
            Type::List(item) | Type::Set(item) | Type::Maybe(item) => item.has(is_it),
            Type::Dict(key, value) => key.has(is_it) || value.has(is_it),
            Type::Tuple(parts) | Type::Class(_, parts) => parts.iter().any(|part| part.has(is_it)),
            Type::Rust(one) => one.args.iter().any(|arg| arg.has(is_it)),
            Type::Function(one) => {
                one.gives.has(is_it) || one.takes.iter().any(|taken| taken.ty.has(is_it))
            }
            _ => false,
        };
        is_inside || is_it(self)
    }

    /// Whether what Rust looks at is not what somebody keeps: a text, bytes, a list, or any of several.
    pub fn is_slice(&self) -> bool {
        matches!(self, Type::Str | Type::Bytes | Type::List(_) | Type::Any(..))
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
            Type::List(inner) | Type::Maybe(inner) | Type::Set(inner) => inner.foreign_in(is_it),
            Type::Tuple(parts) => parts.iter().find_map(|part| part.foreign_in(is_it)),
            Type::Dict(_, value) => value.foreign_in(is_it),
            _ => None,
        }
    }

    /// Whether a value of type `given` may stand where this type is wanted.
    pub fn takes(&self, given: &Type) -> bool {
        match (self, given) {
            (Type::Broken, _) | (_, Type::Broken) => true,
            (Type::List(wanted), Type::List(given)) => wanted.takes(given),
            (Type::Set(wanted), Type::Set(given)) => wanted.takes(given),
            (Type::Tuple(wanted), Type::Tuple(given)) => {
                let mut parts = wanted.iter().zip(given);
                wanted.len() == given.len() && parts.all(|(wanted, given)| wanted.takes(given))
            }

            (Type::Dict(key, value), Type::Dict(given_key, given)) => {
                key.takes(given_key) && value.takes(given)
            }
            (Type::Maybe(wanted), Type::Maybe(given)) => wanted.takes(given),
            (Type::Class(name, wanted), Type::Class(other, given)) => {
                name == other && wanted.iter().zip(given).all(|(one, given)| one.takes(given))
            }

            (Type::Rust(wanted), Type::Rust(given)) => {
                let mut args = wanted.args.iter().zip(&given.args);
                wanted.path == given.path && args.all(|(one, given)| one.takes(given))
            }

            (Type::Function(wanted), Type::Function(given)) => {
                let mut takes = wanted.takes.iter().zip(&given.takes);
                wanted.takes.len() == given.takes.len()
                    && takes.all(|(wanted, given)| given.ty.takes(&wanted.ty))
                    && wanted.gives.takes(&given.gives)
            }
            _ => self == given,
        }
    }

    /// The type that a value has when something is worked out with it.
    pub fn widened(&self) -> &Type {
        match self {
            Type::Sized(size) if size.is_float() => &Type::Float,
            Type::Sized(_) => &Type::Int,
            ty => ty,
        }
    }

    /// Whether arithmetic works with it.
    pub fn is_number(&self) -> bool {
        matches!(self, Type::Int | Type::BigInt | Type::Float | Type::Broken)
    }

    /// Whether two of them can be put in order.
    pub fn has_order(&self) -> bool {
        match self {
            Type::Tuple(parts) => parts.iter().all(Type::has_order),
            Type::Param(one) => one.can.order,
            Type::Bool | Type::Str | Type::Bytes | Type::Distinct(..) | Type::Sized(_) => true,
            ty => ty.is_number(),
        }
    }

    /// Whether a value can change while it stays the same one.
    pub fn can_change(&self) -> bool {
        match self.bare() {
            Type::List(_) | Type::Set(_) | Type::Dict(..) | Type::Class(..) | Type::Any(..) => true,
            Type::Param(one) => !one.can.is_fixed(),
            Type::Tuple(parts) => parts.iter().any(Type::can_change),
            Type::Enum(one) => one.can_change,
            Type::Rust(one) => one.can_change,
            _ => false,
        }
    }

    /// Whether it can be the key of a dict.
    pub fn is_key(&self) -> bool {
        match self {
            Type::Int | Type::BigInt | Type::Bool | Type::Str | Type::Bytes | Type::Broken => true,
            Type::Sized(size) => !size.is_float(),
            Type::Tuple(parts) => parts.iter().all(Type::is_key),
            Type::Param(one) => one.can.key,
            Type::Enum(one) => one.is_key,
            Type::Maybe(base) | Type::Distinct(_, base) => base.is_key(),
            Type::Rust(one) => one.is_key,
            _ => false,
        }
    }

    /// Whether it has a text that everybody writes the same way.
    pub fn has_text(&self) -> bool {
        matches!(
            self,
            Type::Int | Type::BigInt | Type::Float | Type::Bool | Type::Str | Type::Broken
        )
    }

    /// Whether `own` hands over the thing itself, where others share a pointer to it or only look at it.
    pub fn can_be_own(&self) -> bool {
        let is_held = matches!(self, Type::List(_) | Type::Dict(..) | Type::Set(_) | Type::Rust(_));
        !self.is_plain() && (is_held || matches!(self, Type::Str | Type::Bytes))
    }

    /// Whether a value is so small that using it twice costs nothing.
    pub fn is_plain(&self) -> bool {
        match self.bare() {
            Type::BigInt
            | Type::Str
            | Type::Bytes
            | Type::Rust(_)
            | Type::Param(_)
            | Type::Function(_) => false,
            Type::Tuple(parts) => parts.iter().all(Type::is_plain),
            Type::Enum(one) => one.is_plain,
            Type::Distinct(_, base) => base.is_plain(),
            ty => !ty.can_change(),
        }
    }
}

impl fmt::Display for Type {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Int => out.write_str("int"),
            Type::BigInt => out.write_str("bigint"),
            Type::Float => out.write_str("float"),
            Type::Bool => out.write_str("bool"),
            Type::Str => out.write_str("str"),

            Type::Bytes => out.write_str("bytes"),
            Type::Sized(size) => out.write_str(size.name()),

            Type::List(item) => write!(out, "list[{item}]"),
            Type::Set(item) => write!(out, "set[{item}]"),
            Type::Tuple(parts) => {
                let parts: Vec<String> = parts.iter().map(Type::to_string).collect();
                write!(out, "tuple[{}]", parts.join(", "))
            }
            Type::Dict(key, value) => write!(out, "dict[{key}, {value}]"),
            Type::Class(name, args) if args.is_empty() => out.write_str(short(name)),
            Type::Class(name, args) => {
                let args: Vec<String> = args.iter().map(Type::to_string).collect();
                write!(out, "{}[{}]", short(name), args.join(", "))
            }

            Type::Param(one) => out.write_str(&one.name),
            Type::Any(name, _) => write!(out, "any {}", short(name)),
            Type::Function(one) => {
                let takes: Vec<String> = one.takes.iter().map(|one| one.ty.to_string()).collect();
                write!(out, "({})", takes.join(", "))?;
                match one.gives {
                    Type::None => Ok(()),
                    _ => write!(out, " -> {}", one.gives),
                }
            }

            Type::Enum(one) if !one.members.is_empty() => {
                let names: Vec<_> = one.members.iter().map(Type::to_string).collect();
                out.write_str(&names.join(" | "))
            }
            Type::Enum(one) => out.write_str(short(&one.name)),
            Type::Distinct(name, _) => out.write_str(short(name)),
            Type::Rust(one) => write!(out, "{one}"),
            Type::Maybe(inner) => write!(out, "{inner} | None"),

            Type::None => out.write_str("None"),
            Type::Broken => out.write_str("?"),
        }
    }
}
