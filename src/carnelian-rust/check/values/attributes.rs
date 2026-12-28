//! What a dot reaches.

use crate::check::checker::Checker;
use crate::program::{Expr, ExprKind};
use crate::syntax::tree;
use crate::types::builtins::Method;
use crate::types::Type;

impl Checker {
    /// `of.name` as a value.
    pub fn field(&mut self, of: &tree::Expr, name: &tree::Name) -> (ExprKind, Type) {
        let of = self.value(of);

        if let Some(ty) = self.field_type(&of.ty, &name.text) {
            return (ExprKind::Field { of: Box::new(of), name: name.text.clone() }, ty);
        }

        if Method::named(&of.ty, &name.text).is_some() {
            let message = format!("`{}` is a method, and here a value is needed", name.text);
            self.wrong_type(name.span, message, "call it", format!("{}(...)", name.text));
        } else {
            self.no_attribute(&of, name);
        }
        self.broken()
    }

    /// The type of a field, if the class has it.
    fn field_type(&self, of: &Type, name: &str) -> Option<Type> {
        let Type::Class(class) = of else {
            return None;
        };

        let fields = &self.heads.get(class)?.params;
        fields.iter().find(|field| field.name == name).map(|field| field.ty.clone())
    }

    /// Says that a value has nothing under this name, unless the value is wrong itself.
    pub fn no_attribute(&mut self, of: &Expr, name: &tree::Name) {
        if of.ty == Type::Broken {
            return;
        }

        let methods = Method::of(&of.ty).iter().map(|(name, _)| name.to_string());
        let mut known: Vec<String> = methods.collect();
        if let Type::Class(class) = &of.ty {
            let fields = self.heads.get(class).map_or(&[][..], |head| &head.params);
            known.extend(fields.iter().map(|field| field.name.clone()));
        }

        let message = format!("{} has no `{}`", of.ty, name.text);
        self.unknown(name.span, message, &name.text, known.iter().map(String::as_str));
    }
}
