//! `any Gate`: values of several types that can do the same.

use std::collections::HashMap;

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{is_public, Asks, Expr, ExprKind};
use crate::syntax::tree::{self, TypeName};
use crate::types::{short, Type};

/// What a file does with objects that may be of a class below the one that it names.
#[derive(Default)]
pub struct KindFacts {
    /// The class that each test of an object asks for, by where the test begins.
    pub tests: HashMap<usize, Type>,
    pub asked: Asks,
    /// The class at the top above that of `self`, in a method which is there because of one above.
    pub top_of_me: Option<String>,
}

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
            return Type::Any(full);
        }

        if !self.classes.contains(&full) {
            self.trait_named(written);
            return Type::Broken;
        }
        if !self.can_be_any(&full, name) {
            return Type::Broken;
        }
        // Rust may have one that no file here knows.
        self.kinds.asked.used.insert(full.clone());
        self.own_type(&full)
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
        if self.errors.contains(class) {
            if of == crate::types::builtins::ROOT_ERROR {
                return true;
            }
            if let Some(family) = crate::types::builtins::family(of) {
                return class == of || self.kind_in_python(class) == Some(family);
            }
        }
        class == of || self.classes_above(class).any(|above| above == of)
    }

    /// The classes that a class is a kind of, the nearest first.
    pub fn classes_above(&self, class: &str) -> impl Iterator<Item = &String> {
        std::iter::successors(self.parents.get(class), |above| self.parents.get(*above))
    }

    /// The nearest class that objects of both classes are a kind of.
    pub fn class_of_both(&self, one: &Type, other: &Type) -> Option<Type> {
        let (Type::Class(first, _), Type::Class(second, _)) = (one, other) else { return None };
        if first == second {
            return Some(one.clone());
        }
        if first.is_error || second.is_error {
            return None;
        }

        let mut line = std::iter::once(&first.path).chain(self.classes_above(&first.path));
        let both = line.find(|name| self.is_kind_of(&second.path, name))?;
        Some(self.own_type(both))
    }

    /// The class that a value of `ty` and one of `other`, which is only worked out where `asked` holds or does not,
    /// are both a kind of. Otherwise it is `ty`.
    pub fn with_other(
        &mut self,
        ty: Type,
        other: &tree::Expr,
        condition: Option<(&tree::Expr, bool)>,
    ) -> Type {
        let is_member = |name: &str| {
            self.parents.contains_key(name) || self.parents.values().any(|above| above == name)
        };
        if !matches!(ty.bare(), Type::Class(name, _) if is_member(&name.path)) {
            return ty;
        }

        let found = self.found.len();
        let other = match condition {
            Some((asked, holds)) => self.supposing(asked, holds, |checker| checker.value(other)),
            None => self.value(other),
        }
        .ty;
        self.found.truncate(found);

        match self.class_of_both(ty.bare(), other.bare()) {
            Some(both) if [&ty, &other].iter().any(|one| matches!(one, Type::Maybe(_))) => {
                both.or_none()
            }
            Some(both) => both,
            None => ty,
        }
    }

    /// Whether a value of type `given` can stand where any `of` is wanted.
    pub fn is_one_of(&self, given: &Type, of: &str) -> bool {
        match given {
            Type::Class(name, _) if self.is_kind_of(name, of) => true,
            Type::Any(name) if self.is_kind_of(name, of) => true,
            ty => self.has_trait(ty, of),
        }
    }

    /// The names of a given error and of the one that is `wanted`, which covers it.
    fn error_as(&self, given: &Type, wanted: &Type) -> Option<(String, String)> {
        if wanted.error_family().is_some() && given != wanted {
            if let (Some(error), Some(target)) = (self.exception_name(given), wanted.key()) {
                if self.covers(target, &error) {
                    return Some((error.to_string(), target.to_string()));
                }
            }
        }

        match (given, wanted) {
            (Type::Class(given, _), Type::Class(of, _))
                if of.is_error && given != of && self.covers(&of.path, &given.path) =>
            {
                Some((given.path.to_string(), of.path.to_string()))
            }
            _ => None,
        }
    }

    /// The value as any of several types, where that is `wanted` and it is one of them.
    pub fn as_any(&mut self, value: Expr, wanted: &Type) -> Expr {
        if let Some((error, target)) = self.error_as(&value.ty, wanted.bare()) {
            self.error_by(&error, &target);
            let span = value.span;
            let kind = ExprKind::AsAny(Box::new(value));
            return Expr { kind, ty: wanted.bare().clone(), span };
        }

        let of = match wanted.bare() {
            Type::Any(of) => of.as_str(),
            // Two instantiations of one class are not a subtype conversion.
            Type::Class(of, _) if !of.is_error && value.ty.bare().key() != Some(&of.path) => {
                of.path.as_str()
            }
            _ => return value,
        };
        if value.ty.bare() == wanted.bare() || matches!(value.ty, Type::Maybe(_)) {
            return value;
        }

        let accepts = match of {
            "__crn_std::sqlite::SqlValue" => {
                if self.numbers.integer() == Type::BigInt && value.ty == Type::BigInt {
                    let why = "choose a SQLite format: i64(n) for INTEGER or str(n) for TEXT";
                    self.wrong(crate::diagnostics::Kind::Type, value.span, why);
                    return self.broken_at(value.span);
                }
                self.record_scalar(&value.ty, crate::stdlib::Direction::ToSqlite)
            }
            _ => self.is_one_of(&value.ty, of),
        };

        if !accepts {
            return value;
        }

        if matches!(wanted.bare(), Type::Class(..)) {
            self.kinds.asked.used.insert(of.to_owned());
        }
        let span = value.span;
        Expr { kind: ExprKind::AsAny(Box::new(value)), ty: wanted.bare().clone(), span }
    }
}
