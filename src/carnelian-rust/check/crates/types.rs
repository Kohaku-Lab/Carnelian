//! Types of crates, and where their values can be.

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::{Item, RustType, Shape};
use crate::program::Expr;
use crate::source::Span;
use crate::syntax::{tree, write_value};
use crate::types::{Foreign, Type};

impl Checker {
    /// What is known about the type of a crate, by its path.
    pub fn type_at(&self, path: &str) -> Option<&RustType> {
        let name = path.split("::").next()?;
        match self.apis.get(name)?.as_ref().ok()?.items.get(path)? {
            Item::Type(one) => Some(one),
            _ => None,
        }
    }

    /// The type of a crate with this path.
    pub fn rust_type(&self, path: &str) -> Option<Type> {
        let one = self.type_at(path)?;
        let (path, borrows, is_clone) = (one.path.clone(), one.borrows, one.is_clone);
        Some(Type::Rust(Box::new(Foreign { path, borrows, is_clone })))
    }

    /// The type of the language for one of Rust, if it has one.
    pub fn type_of_shape(&self, shape: &Shape) -> Option<Type> {
        Some(match shape {
            Shape::Nothing => Type::None,
            Shape::Bool => Type::Bool,
            Shape::Float => Type::Float,
            Shape::Int(_) => Type::Int,
            Shape::Text | Shape::OwnText => Type::Str,

            Shape::Items(item) | Shape::List(item) => {
                Type::List(Box::new(self.type_of_shape(item)?))
            }
            Shape::Maybe(inner) => self.type_of_shape(inner)?.or_none(),
            Shape::Type(path) | Shape::TypeRef(path) => self.rust_type(path)?,
        })
    }

    /// What a value of a type gives when it is gone through, if it is an iterator of a crate.
    pub fn item_shape(&self, ty: &Type) -> Option<&Shape> {
        match ty {
            Type::Rust(one) => self.type_at(&one.path)?.item.as_ref(),
            _ => None,
        }
    }

    /// Checks that whoever gets values of type `ty`, which is written there, can keep them.
    pub fn can_keep(&mut self, ty: &Type, span: Span) {
        if let Some(one) = ty.foreign_in(Foreign::stays) {
            let message = format!("{}, and nobody else can keep it", why_it_stays(one));
            self.wrong(Kind::Type, span, message);
        }
    }

    /// Checks that a class can have a field of type `ty`.
    pub fn can_be_field(&mut self, ty: &Type, span: Span) {
        if let Some(one) = ty.foreign_in(|_| true) {
            let message = format!("a class cannot hold a `{}` so far", one.name());
            let write = format!("def f(it: {}):", one.name());
            self.wrong_type(span, message, "give it to the functions that need it", write);
        }
    }

    /// The value, unless it is something of a crate that cannot be where it stands. Only what is
    /// gone through may be an iterator, and `is_source` says that this is.
    pub fn in_its_place(&mut self, value: Expr, written: &tree::Expr, is_source: bool) -> Expr {
        let span = value.span;
        if !is_source && self.item_shape(&value.ty).is_some() {
            let message = format!("a `{}` is only gone through, and once", value.ty);
            let write = format!("for one in {}:", write_value(written));
            self.wrong_type(span, message, "go through it", write);
            return self.broken_at(span);
        }

        let is_many = matches!(value.ty.bare(), Type::List(_) | Type::Dict(..));
        let Some(one) = value.ty.foreign_in(Foreign::stays).filter(|_| is_many) else {
            return value;
        };
        let message = format!("{}, and cannot be kept in a list or a dict", why_it_stays(one));
        let wrong = Diagnostic::new(Kind::Type, span, message);
        self.found.push(wrong.or("keep what you need of each", "[one.... for one in ...]"));
        self.broken_at(span)
    }
}

/// Why nothing else can keep a value of this type.
fn why_it_stays(one: &Foreign) -> String {
    let name = one.name();
    match one.borrows {
        true => format!("a `{name}` looks into something else"),
        false => format!("a `{name}` cannot be copied"),
    }
}
