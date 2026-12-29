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

        if self.has_method(&of.ty, &name.text) {
            let message = format!("`{}` is a method, and here a value is needed", name.text);
            self.wrong_type(name.span, message, "call it", format!("{}(...)", name.text));
        } else {
            self.no_attribute(&of, name);
        }
        self.broken()
    }

    /// Whether a type has a method with this name.
    fn has_method(&self, of: &Type, name: &str) -> bool {
        let is_its = match of {
            Type::Class(class) => self.methods.contains_key(&(class.clone(), name.to_owned())),
            Type::Enum(one) => self.methods.contains_key(&(one.name.clone(), name.to_owned())),
            Type::Rust(one) => {
                self.type_at(&one.path).is_some_and(|one| one.functions.contains_key(name))
            }
            _ => false,
        };
        is_its || Method::named(of, name).is_some()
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
        if let Type::Maybe(_) = of.ty {
            return self.may_be_none(of, &format!("which has no `{}`", name.text));
        }

        let methods = Method::of(&of.ty).iter().map(|(name, _)| name.to_string());
        let mut known: Vec<String> = methods.collect();
        let is_enum = matches!(of.ty, Type::Enum(_));
        if let Some(class) = of.ty.key() {
            let fields = self.heads.get(class).map_or(&[][..], |head| &head.params);
            known.extend(fields.iter().map(|field| field.name.clone()));
            let methods = self.methods.keys().filter(|(of, _)| *of == class);
            known.extend(methods.map(|(_, name)| name.clone()));
        }

        let message = format!("{} has no `{}`", of.ty, name.text);
        if is_enum && known.is_empty() {
            let write = "match ...:".to_owned();
            return self.wrong_type(name.span, message, "look at what it holds", write);
        }
        self.unknown(name.span, message, &name.text, known.iter().map(String::as_str));
    }
}
