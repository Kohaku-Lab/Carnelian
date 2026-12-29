//! What a dot reaches.

use crate::check::checker::{Checker, Head};
use crate::check::declarations::with_types;
use crate::program::{Expr, ExprKind};
use crate::syntax::tree;
use crate::types::builtins::Method;
use crate::types::{Chosen, Type};

impl Checker {
    /// `of.name` as a value, which is `whole`.
    pub fn field(
        &mut self,
        of: &tree::Expr,
        name: &tree::Name,
        whole: &tree::Expr,
    ) -> (ExprKind, Type) {
        let of = self.value(of);

        if let Some(ty) = self.field_type(&of.ty, &name.text) {
            self.is_of_this_file(&of.ty, name);
            return (ExprKind::Field { of: Box::new(of), name: name.text.clone() }, ty);
        }

        if let Some(shape) = self.rust_field(&of.ty, &name.text) {
            return self.read_field(of, name, shape, whole);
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
            Type::Class(class, _) => self.methods.contains_key(&(class.clone(), name.to_owned())),
            Type::Enum(one) => self.methods.contains_key(&(one.name.clone(), name.to_owned())),
            Type::Param(_) | Type::Any(..) => self.method_of(of, name).is_some(),
            Type::Rust(one) => self.has_rust_method(one, name),
            _ => false,
        };
        is_its || Method::named(of, name).is_some()
    }

    /// The type of a field, if the class has it.
    pub fn field_type(&self, of: &Type, name: &str) -> Option<Type> {
        let class = match of {
            Type::Class(class, _) => class,
            // Every kind of a class has its fields.
            Type::Any(class, _) if self.classes.contains(class) => class,
            _ => return None,
        };

        let head = self.heads.get(class)?;
        let field = head.params.iter().find(|field| field.name == name)?;
        Some(self.inside(of, &field.ty))
    }

    /// A type in the class of `of`, with what stands in the brackets of `of` for its open ones.
    pub fn inside(&self, of: &Type, ty: &Type) -> Type {
        let Type::Class(class, args) = of else {
            return ty.clone();
        };
        ty.with(&self.args_of(class, args))
    }

    /// What the open types of a class stand for.
    fn args_of(&self, class: &str, args: &[Type]) -> Chosen {
        let open = self.open_classes.get(class).into_iter().flatten();
        open.map(|one| one.name.clone()).zip(args.iter().cloned()).collect()
    }

    /// What a method of a class takes and gives, for these types in its brackets.
    pub fn of_class(&self, class: &str, args: &[Type], head: &Head) -> Head {
        with_types(head, &self.args_of(class, args))
    }

    /// The name under which a method of a type is known: that of the type, or of a trait that it has.
    pub fn owner_of(&self, ty: &Type, method: &str) -> String {
        let has = |of: &&String| self.methods.contains_key(&((*of).clone(), method.to_owned()));
        match ty {
            Type::Param(one) => one.traits.iter().find(has).cloned().unwrap_or_default(),
            ty => {
                let own = self.key_of(ty).unwrap_or_default();
                let kept = self.kept.get(&own).into_iter().flatten();
                std::iter::once(&own).chain(kept).find(has).cloned().unwrap_or(own)
            }
        }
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
        if let Some(one) = of.ty.foreign().and_then(|one| self.type_at(&one.path)) {
            known.extend(one.fields.keys().cloned());
        }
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
