//! `any Gate`: values of several types that can do the same.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::syntax::tree::TypeName;
use crate::types::Type;

impl Checker {
    /// `any name`, for a trait or for a class with others that are a kind of it.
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
        if !self.parents.values().any(|parent| *parent == full) {
            let message = format!("nothing else is a kind of `{}`", name.text);
            self.wrong_type(name.span, message, "write the class alone", name.text.clone());
            return Type::Broken;
        }

        if self.errors.contains(&full) {
            let message = format!("`{}` is an error, and is only raised and caught", name.text);
            self.wrong(Kind::Type, name.span, message);
            return Type::Broken;
        }
        Type::Any(full, true)
    }

    /// Whether a class is another one, or a kind of it.
    pub fn is_kind_of(&self, class: &str, of: &str) -> bool {
        let mut here = Some(class);
        while let Some(name) = here {
            if name == of {
                return true;
            }
            here = self.parents.get(name).map(String::as_str);
        }
        false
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
    pub fn as_any(&self, value: Expr, wanted: &Type) -> Expr {
        let Type::Any(of, _) = wanted.bare() else {
            return value;
        };
        if value.ty.bare() == wanted.bare() || matches!(value.ty, Type::Maybe(_)) {
            return value;
        }
        if !self.is_one_of(&value.ty, of) {
            return value;
        }

        let span = value.span;
        Expr { kind: ExprKind::AsAny(Box::new(value)), ty: wanted.bare().clone(), span }
    }
}
