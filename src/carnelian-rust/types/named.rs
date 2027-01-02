//! Types that a program declares, and numbers of a size.

use std::cmp::Ordering;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::Arc;

use crate::syntax::tree::OWN;
use crate::types::{short, Type};

/// A class has the same identity wherever its path points to the same declaration.
#[derive(Clone, Debug)]
pub struct ClassName {
    pub path: String,
    pub is_error: bool,
    /// The Rust name of the data, without the module path.
    pub rust: String,
}

impl ClassName {
    /// The name assigned at the declaration, with the path used by this module.
    pub fn of(path: &str, is_error: bool, taken: &std::collections::HashSet<String>) -> Arc<Self> {
        use crate::types::rust::{choose, RustKind};
        let rust = choose(short(path), RustKind::Type, taken);
        Arc::new(Self { path: path.to_owned(), is_error, rust })
    }
}

impl Deref for ClassName {
    type Target = str;

    fn deref(&self) -> &str {
        &self.path
    }
}

impl std::fmt::Display for ClassName {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.path)
    }
}

impl PartialEq for ClassName {
    fn eq(&self, other: &Self) -> bool {
        self.path == other.path
    }
}

impl Eq for ClassName {}

impl Hash for ClassName {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.path.hash(state);
    }
}

impl PartialOrd for ClassName {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ClassName {
    fn cmp(&self, other: &Self) -> Ordering {
        self.path.cmp(&other.path)
    }
}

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
    /// The class that holds the literal segments and values of a template.
    pub const TEMPLATE: &'static str = "carnelian_std::Template";

    /// A template with one type for all its holes.
    pub fn template(item: Type) -> Type {
        Type::Class(ClassName::of(Self::TEMPLATE, false, &Default::default()), vec![item])
    }

    /// The value type of a template.
    pub fn template_item(&self) -> Option<&Type> {
        match self {
            Type::Class(name, args) if name.path == Self::TEMPLATE => args.first(),
            _ => None,
        }
    }

    /// Whether this type can be one member of a closed union.
    pub fn union_member(&self) -> bool {
        self.is_number()
            || matches!(self, Type::Bool | Type::Str | Type::Bytes)
            || matches!(self, Type::Enum(one) if one.members.is_empty())
            || matches!(self, Type::Class(_, args) if args.is_empty())
    }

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

/// An endpoint of the range of a fixed-width integer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    Min,
    Max,
}

/// How much room a number has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Size {
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    Usize,
    F32,
    F64,
}

impl Size {
    /// All of them, as Rust and the language call them.
    pub const ALL: [(&'static str, Size); 11] = [
        ("i8", Size::I8),
        ("i16", Size::I16),
        ("i32", Size::I32),
        ("i64", Size::I64),
        ("u8", Size::U8),
        ("u16", Size::U16),
        ("u32", Size::U32),
        ("u64", Size::U64),
        ("usize", Size::Usize),
        ("f32", Size::F32),
        ("f64", Size::F64),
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
        matches!(self, Size::F32 | Size::F64)
    }

    /// Inclusive integer limits. The target, not this compiler, sets the upper limit of usize.
    fn bounds(self) -> Option<(i128, Option<i128>)> {
        let fixed = |lo: i128, hi: i128| Some((lo, Some(hi)));
        match self {
            Size::I8 => fixed(i8::MIN.into(), i8::MAX.into()),
            Size::I16 => fixed(i16::MIN.into(), i16::MAX.into()),
            Size::I32 => fixed(i32::MIN.into(), i32::MAX.into()),
            Size::I64 => fixed(i64::MIN.into(), i64::MAX.into()),

            Size::U8 => fixed(0, u8::MAX.into()),
            Size::U16 => fixed(0, u16::MAX.into()),
            Size::U32 => fixed(0, u32::MAX.into()),
            Size::U64 => fixed(0, u64::MAX.into()),
            Size::Usize => Some((0, None)),
            Size::F32 | Size::F64 => None,
        }
    }

    /// Which end of the range this literal names, if either.
    pub fn limit(self, number: i128) -> Option<Limit> {
        let (low, high) = self.bounds()?;
        if low == number {
            Some(Limit::Min)
        } else {
            (high == Some(number)).then_some(Limit::Max)
        }
    }

    /// Whether an int of the language that is written out fits into it.
    pub fn holds(self, number: i64) -> bool {
        let Some((low, high)) = self.bounds() else { return true };
        let n = i128::from(number);
        low <= n && high.is_none_or(|max| n <= max)
    }

    /// Whether a float that is written out fits into it.
    pub fn holds_float(self, number: f64) -> bool {
        self == Size::F64
            || self == Size::F32 && ((number as f32).is_finite() || !number.is_finite())
    }
}

/// Whether a type with this name is data that the Rust of the project itself declares.
pub fn is_of_project(name: &str) -> bool {
    name.split_once("::").is_some_and(|(first, _)| first == OWN)
}
