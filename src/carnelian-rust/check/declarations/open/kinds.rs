//! `any Gate`: values of several types that can do the same.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{is_public, Expr, ExprKind};
use crate::syntax::tree::TypeName;
use crate::types::{short, Type};

impl Checker {
    /// `any name`, for a trait or for a class that others may be a kind of.
    pub fn any_type(&mut self, written: &TypeName) -> Type {
        let name = &written.name;
        let full = self.full(&name.text);
        if let Some(one) = self.traits.get(&full) {
            if one.has_self {
                let message = format!("`{}` is about two values of one type", name.text);
                let write = format!("def f[T: {}](one: T, other: T):", name.text);
                self.wrong_type(name.span, message, "say that they are of one", write);
                return Type::Broken;
            }
            return Type::Any(full, false);
        }

        if !self.classes.contains(&full) {
            self.trait_named(written);
            return Type::Broken;
        }
        if !self.can_be_any(&full, name) {
            return Type::Broken;
        }
        self.any_classes.insert(full.clone());
        Type::Any(full, true)
    }

    /// Checks that a class can stand behind `any`.
    fn can_be_any(&mut self, full: &str, name: &crate::syntax::tree::Name) -> bool {
        if self.errors.contains(full) {
            let message = format!("`{}` is an error, and is only raised and caught", name.text);
            self.wrong(Kind::Type, name.span, message);
            return false;
        }

        let why = if self.is_struct_class(full) {
            Some(format!("`{}` is a struct, and nothing is a kind of it", name.text))
        } else if self.open_classes.get(full).is_some_and(|open| !open.is_empty()) {
            Some(format!("`{}` leaves a type open, and nothing is a kind of it", name.text))
        } else if full.contains("::") && !self.blueprints.contains_key(full) {
            Some(format!("`{}` is of Rust, and nothing is a kind of it", name.text))
        } else if !is_public(short(full)) && !self.parents.values().any(|parent| parent == full) {
            Some(format!("nothing else is a kind of `{}`", name.text))
        } else {
            None
        };

        if let Some(message) = why {
            self.wrong_type(name.span, message, "write the class alone", name.text.clone());
            return false;
        }
        true
    }

    /// Whether a class is a struct.
    fn is_struct_class(&self, full: &str) -> bool {
        match full.contains("::") {
            true => self.blueprints.get(full).is_some_and(|one| one.class.is_struct),
            false => self.own_blueprints.iter().any(|one| one.name.text == full && one.is_struct),
        }
    }

    /// Whether a class is another one, or a kind of it.
    pub fn is_kind_of(&self, class: &str, of: &str) -> bool {
        class == of || self.classes_above(class).any(|above| above == of)
    }

    /// The classes that a class is a kind of, the nearest first.
    pub fn classes_above(&self, class: &str) -> impl Iterator<Item = &String> {
        std::iter::successors(self.parents.get(class), |above| self.parents.get(*above))
    }

    /// Whether a value of type `given` can stand where any `of` is wanted.
    pub fn is_one_of(&self, given: &Type, of: &str) -> bool {
        match given {
            Type::Class(name, _) if self.is_kind_of(name, of) => true,
            Type::Any(name, _) if self.is_kind_of(name, of) => true,
            ty => self.has_trait(ty, of),
        }
    }

    /// The value as any of several types, where that is `wanted` and it is one of them.
    pub fn as_any(&mut self, value: Expr, wanted: &Type) -> Expr {
        let Type::Any(of, _) = wanted.bare() else {
            return value;
        };
        if value.ty.bare() == wanted.bare() || matches!(value.ty, Type::Maybe(_)) {
            return value;
        }

        let accepts = match of.as_str() {
            "__crn_std::sqlite::SqlValue" => {
                self.record_scalar(&value.ty, crate::stdlib::Direction::ToSqlite)
            }
            _ => self.is_one_of(&value.ty, of),
        };
        if !accepts {
            return value;
        }

        let span = value.span;
        Expr { kind: ExprKind::AsAny(Box::new(value)), ty: wanted.bare().clone(), span }
    }
}
