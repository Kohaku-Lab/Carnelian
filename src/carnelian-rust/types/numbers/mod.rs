//! The meanings of unqualified numeric names in a source project.

use crate::types::{Size, Type};

/// The integer type selected for unqualified numbers.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum Integers {
    #[default]
    I64,
    I32,
    Big,
}

/// The precision selected for unqualified floating-point numbers.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum Floats {
    #[default]
    F64,
    F32,
}

/// Only explicitly selected widths override an earlier choice.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub struct Numbers {
    pub int: Option<Integers>,
    pub float: Option<Floats>,
}

impl Numbers {
    /// A project choice with command-line overrides.
    pub fn with(self, options: Self) -> Self {
        Self { int: options.int.or(self.int), float: options.float.or(self.float) }
    }

    /// A selection from either the command line or the project metadata.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        match key {
            "int" if self.int.is_some() => return Err("`int` was set twice".into()),
            "float" if self.float.is_some() => return Err("`float` was set twice".into()),
            "int" => {
                self.int = Some(match value {
                    "i64" => Integers::I64,
                    "i32" => Integers::I32,
                    "bigint" => Integers::Big,
                    _ => return Err(format!("`int` takes i64, i32 or bigint, not `{value}`")),
                })
            }

            "float" => {
                self.float = Some(match value {
                    "f64" => Floats::F64,
                    "f32" => Floats::F32,
                    _ => return Err(format!("`float` takes f64 or f32, not `{value}`")),
                })
            }
            _ => return Err(format!("unknown setting `{key}`; use `int` or `float`")),
        }
        Ok(())
    }

    /// The type of a source integer, distinct from a machine position.
    pub fn integer(self) -> Type {
        match self.int.unwrap_or_default() {
            Integers::I64 => Type::Int,
            Integers::I32 => Type::Sized(Size::I32),
            Integers::Big => Type::BigInt,
        }
    }

    /// The type of a source float.
    pub fn floating(self) -> Type {
        match self.float.unwrap_or_default() {
            Floats::F64 => Type::Float,
            Floats::F32 => Type::Sized(Size::F32),
        }
    }

    /// The concrete type of a builtin spelling at its declaration site.
    pub fn named(self, name: &str) -> Option<Type> {
        match name {
            "int" => Some(self.integer()),
            "float" => Some(self.floating()),
            _ => Type::named(name),
        }
    }

    /// The two widths in a form suitable for diagnostics and generated files.
    pub fn description(self) -> Option<String> {
        let int = match self.int.unwrap_or_default() {
            Integers::I64 => "i64",
            Integers::I32 => "i32",
            Integers::Big => "bigint",
        };
        let float = if self.float == Some(Floats::F32) { "f32" } else { "f64" };
        (int != "i64" || float != "f64").then(|| format!("int={int}, float={float}"))
    }
}
