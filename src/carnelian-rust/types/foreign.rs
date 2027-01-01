//! Types that a Rust crate brings along.

use std::fmt;

use crate::types::{Named, Type};

/// A type of a crate, with what a program has to know about its values.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Foreign {
    /// The path that Rust knows it by, such as `regex::Regex`.
    pub path: String,
    /// The types in its brackets, such as the `File` of `BufWriter[File]`.
    pub args: Vec<Type>,
    /// The type arguments that stand directly in a public tuple field.
    pub stored: Vec<usize>,
    /// Whether a value looks into something else, and cannot outlive that.
    pub borrows: bool,
    /// The lifetimes Rust requires in an async function signature.
    pub lifetimes: usize,
    /// Whether its values can be copied.
    pub is_clone: bool,
    /// Whether Rust copies them by itself.
    pub is_copy: bool,
    /// Whether one of its methods changes the value.
    pub can_change: bool,
    /// Whether it can be the key of a dict.
    pub is_key: bool,
}

impl Type {
    /// Changing the contents of an atomic does not require a mutable Rust reference.
    pub fn atomic_state(&self) -> bool {
        match self.bare().held() {
            Type::Rust(one) => {
                one.path.starts_with("std::sync::atomic::Atomic")
                    || matches!(one.path.as_str(), "std::sync::Arc" | "axum::extract::State")
                        && one.args.first().is_some_and(Type::atomic_state)
            }
            Type::Tuple(items) => items.iter().any(Type::atomic_state),
            _ => false,
        }
    }

    /// The language tracks observable writes even through immutable Rust handles.
    pub fn can_observe_changes(&self) -> bool {
        self.can_change() || self.atomic_state()
    }

    /// A concrete slice inside a Rust type, distinct from a language string or bytes value.
    pub fn slice_argument(&self) -> bool {
        matches!(self, Self::Rust(one) if matches!(one.path.as_str(), "&[u8]" | "&str"))
    }

    /// The output and error type of an unpolled call supplied directly to Rust.
    pub fn work_output(&self) -> Option<&super::Signature> {
        let Type::Rust(one) = self else { return None };
        let [Type::Function(result)] = one.args.as_slice() else { return None };
        (one.path == "impl Future").then_some(result)
    }

    /// The borrowed error available during cleanup, with the original value still in flight.
    pub fn exception() -> Self {
        Self::Rust(Box::new(Foreign {
            path: "<with>::Exception".to_owned(),
            borrows: true,
            is_copy: true,
            is_clone: true,
            ..Foreign::default()
        }))
    }

    /// Whether this value is the borrowed error, with or without `None`.
    pub fn is_exception(&self) -> bool {
        matches!(self.bare(), Type::Rust(one) if one.path == "<with>::Exception")
    }
}

impl Foreign {
    /// The enum information used to check its variants in a pattern.
    pub fn enum_name(&self) -> Named {
        Named {
            name: self.path.clone(),
            members: vec![],
            is_plain: self.is_copy,
            is_key: self.is_key,
            can_change: self.can_change,
        }
    }

    /// The last part of its path.
    pub fn name(&self) -> &str {
        self.path.rsplit("::").next().unwrap_or(&self.path)
    }

    /// A single owner keeps both a loan and a callback until the adapter is released.
    pub fn holds_callback(&self) -> bool {
        self.borrows
            && !self.is_clone
            && self.args.iter().any(|arg| matches!(arg, Type::Function(_)))
    }

    /// Whether a value stays where it was made, because nothing else could keep it.
    pub fn stays(&self) -> bool {
        self.borrows || !self.is_clone
    }
}

impl fmt::Display for Foreign {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.name())?;
        if self.args.is_empty() {
            return Ok(());
        }
        let args: Vec<String> = self.args.iter().map(Type::to_string).collect();
        write!(out, "[{}]", args.join(", "))
    }
}
