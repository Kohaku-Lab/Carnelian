//! Types that a program declares, and numbers of a size.

use crate::syntax::tree::OWN;
use crate::types::Type;

/// An enum of the program, with what a type has to know about its values.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Named {
    pub name: String,
    /// The alternatives of a union, empty for an explicit enum.
    pub members: Vec<Type>,
    /// Whether something in a value can change.
    pub can_change: bool,
    /// Whether a value can be the key of a dict.
    pub is_key: bool,
    /// Whether a value is so small that it is copied freely.
    pub is_plain: bool,
}

impl Type {
    /// The alternatives when the type is a union.
    pub fn union(&self) -> Option<&Named> {
        match self {
            Type::Enum(one) if !one.members.is_empty() => Some(one),
            _ => None,
        }
    }

    /// The variant that holds this type in a union.
    pub fn tag(&self) -> String {
        let mut name = self.to_string();
        if let Some(first) = name.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        name
    }
}

/// How much room a number has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Size {
    I8,
    I16,
    I32,
    U8,
    U16,
    U32,
    U64,
    Usize,
    F32,
}

impl Size {
    /// All of them, as Rust and the language call them.
    pub const ALL: [(&'static str, Size); 9] = [
        ("i8", Size::I8),
        ("i16", Size::I16),
        ("i32", Size::I32),
        ("u8", Size::U8),
        ("u16", Size::U16),
        ("u32", Size::U32),
        ("u64", Size::U64),
        ("usize", Size::Usize),
        ("f32", Size::F32),
    ];

    /// The one with this name.
    pub fn named(name: &str) -> Option<Size> {
        Size::ALL.iter().find(|(one, _)| *one == name).map(|(_, size)| *size)
    }

    /// Its name.
    pub fn name(self) -> &'static str {
        Size::ALL.iter().find(|(_, one)| *one == self).map_or("", |(name, _)| name)
    }

    /// Whether it is for numbers with a point.
    pub fn is_float(self) -> bool {
        self == Size::F32
    }

    /// Whether an int of the language that is written out fits into it.
    pub fn holds(self, number: i64) -> bool {
        match self {
            Size::I8 => i8::try_from(number).is_ok(),
            Size::I16 => i16::try_from(number).is_ok(),
            Size::I32 => i32::try_from(number).is_ok(),
            Size::U8 => u8::try_from(number).is_ok(),
            Size::U16 => u16::try_from(number).is_ok(),
            Size::U32 => u32::try_from(number).is_ok(),
            Size::U64 | Size::Usize => number >= 0,
            Size::F32 => true,
        }
    }

    /// Whether a float that is written out fits into it.
    pub fn holds_float(self, number: f64) -> bool {
        self.is_float() && ((number as f32).is_finite() || !number.is_finite())
    }
}

/// Whether a type with this name is data that the Rust of the project itself declares.
pub fn is_of_project(name: &str) -> bool {
    name.split_once("::").is_some_and(|(first, _)| first == OWN)
}
