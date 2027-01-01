//! What a dot reaches.

use crate::check::checker::{Checker, Head};
use crate::check::declarations::with_types;
use crate::check::flow::canonical_place;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::syntax::tree;
use crate::types::builtins::Method;
use crate::types::{short, Chosen, Type};

impl Checker {
    /// The class that a value names, unless the name means something else here.
    pub fn class_named(&self, value: &tree::Expr) -> Option<String> {
        let tree::ExprKind::Name(name) = &value.kind else {
            return None;
        };

        let is_free = self.meaning(name).is_none();
        let full = self.full(name);
        (is_free && self.classes.contains(&full)).then_some(full)
    }

    /// Reads a constant of a class or an enum by its full owner name, if one exists.
    pub fn class_const(&mut self, owner: &str, name: &tree::Name) -> Option<(ExprKind, Type)> {
        let key = (owner.to_owned(), name.text.clone());
        let value = &self.class_consts.get(&key)?.value;
        let ty = value.ty.clone();
        let lazy = !value.is_static_value();
        let owner_ty = self.own_type(owner);
        self.is_of_this_file(&owner_ty, name);
        Some((
            ExprKind::ClassConst { of: owner.to_owned(), name: name.text.clone(), lazy, by: None },
            ty,
        ))
    }

    /// `of.name` as a value: an enum constant/variant, a class constant, or a field.
    pub fn attribute(
        &mut self,
        of: &tree::Expr,
        name: &tree::Name,
        whole: &tree::Expr,
    ) -> (ExprKind, Type) {
        if matches!(&of.kind, tree::ExprKind::Name(word) if word == "cls") {
            if let Some(owner) = self.cls_owner.clone() {
                if self.enums.contains_key(&owner) {
                    return match self.class_const(&owner, name) {
                        Some(found) => found,
                        None => self.variant(&owner, name, None, whole),
                    };
                }
                return self.class_attribute(&owner, name);
            }
        }

        if let Some(one) = self.enum_named(of) {
            return match self.class_const(&one, name) {
                Some(found) => found,
                None => self.variant(&one, name, None, whole),
            };
        }

        if let Some(one) = self.class_named(of) {
            return self.class_attribute(&one, name);
        }
        if let tree::ExprKind::Name(owner) = &of.kind {
            if self.meaning(owner).is_none() && self.taken_type(owner).is_some() {
                return self.rust_constant(owner, name, whole);
            }
        }
        self.field(of, name, whole)
    }

    /// `Class.name`, reading a class constant or explaining why it is not available on the class.
    pub fn class_attribute(&mut self, class: &str, name: &tree::Name) -> (ExprKind, Type) {
        if let Some(found) = self.class_const(class, name) {
            return found;
        }

        let owner_ty = self.own_type(class);
        let property = self
            .method_of(&owner_ty, &name.text)
            .is_some_and(|h| h.method_kind == tree::MethodKind::Property);

        if property || self.field_type(&owner_ty, &name.text).is_some() {
            let kind = if property { "property" } else { "field" };
            let message = format!(
                "`{}` is a {kind} of each `{}`, not a class constant",
                name.text,
                short(class)
            );
            self.wrong(Kind::Type, name.span, message);
            return self.broken();
        }

        if self.has_method(&owner_ty, &name.text) {
            let message = format!("`{}` is a method, and here a value is needed", name.text);
            self.wrong_type(name.span, message, "call it", format!("{}(...)", name.text));
            return self.broken();
        }

        let mut known: Vec<String> = self
            .class_consts
            .keys()
            .filter_map(|(of, one)| (of == class).then_some(one.clone()))
            .collect();
        known.sort();
        let message = format!("`{}` has no `{}`", short(class), name.text);
        self.unknown(name.span, message, &name.text, known.iter().map(String::as_str));
        self.broken()
    }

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
            let made = Expr {
                kind: ExprKind::Field { of: Box::new(of), name: name.text.clone() },
                ty: ty.held().clone(),
                span: whole.span,
            };

            let narrowed = self.narrowed(made);
            return (narrowed.kind, narrowed.ty);
        }

        if let Some(field) = self.common_field(&of, &name.text, whole.span) {
            return field;
        }

        let getter = |h: &Head| h.method_kind == tree::MethodKind::Property;
        if let Some(head) = self.method_of(&of.ty, &name.text).filter(getter) {
            return self.read_property(of, name, &head, whole);
        }

        if let Some(found) = self.instance_const(&of, name) {
            return found;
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

    /// Reads a class or enum constant through an instance (`self.LIMIT`, `shop.LIMIT`).
    fn instance_const(&mut self, of: &Expr, name: &tree::Name) -> Option<(ExprKind, Type)> {
        let owner = match &of.ty {
            Type::Class(class, _) => class.path.clone(),
            Type::Enum(one) => one.name.clone(),
            _ => return None,
        };

        let (mut kind, ty) = self.class_const(&owner, name)?;
        let is_class = matches!(of.ty, Type::Class(..));
        self.kinds.asked.of_class.insert(name.text.clone());
        if !of.may_act_or_stop() {
            if let ExprKind::ClassConst { by, .. } = &mut kind {
                *by = is_class.then(|| Box::new(of.clone()));
            }
            return Some((kind, ty));
        }

        let span = name.span;
        Some(self.once("owner", of.clone(), |_, of| {
            if let ExprKind::ClassConst { by, .. } = &mut kind {
                *by = is_class.then(|| Box::new(of));
            }
            Expr { kind, ty, span }
        }))
    }

    /// Whether a type has a method with this name.
    fn has_method(&self, of: &Type, name: &str) -> bool {
        let is_its = match of {
            Type::Class(class, _) => {
                self.methods.contains_key(&(class.path.clone(), name.to_owned()))
            }
            Type::Enum(one) => self.methods.contains_key(&(one.name.clone(), name.to_owned())),
            Type::Param(_) | Type::Any(..) => self.method_of(of, name).is_some(),
            Type::Rust(one) => self.has_rust_method(one, name),
            _ => false,
        };
        is_its || Method::named(of, name).is_some()
    }

    /// The type of a field, if the class has it.
    pub fn field_type(&self, of: &Type, name: &str) -> Option<Type> {
        if let Some(field) = self.error_field(of, name) {
            return field;
        }
        let class = match of {
            Type::Class(class, _) => &class.path,
            Type::Any(class) if self.classes.contains(class) => class,
            _ => return None,
        };
        let field = self.heads.get(class)?.params.iter().find(|field| field.name == name)?;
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

    /// A test that narrows the place to a member supporting the operation.
    pub fn union_hint(&self, of: &Expr, accepts: impl Fn(&Type) -> bool) -> Option<String> {
        let member = of.ty.union()?.members.iter().find(|ty| accepts(ty))?;
        let place = canonical_place(of)?;
        let root = self.vars[place.var].name.clone();
        let written = std::iter::once(root).chain(place.fields).collect::<Vec<_>>().join(".");
        Some(format!("if isinstance({written}, {member}):"))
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
        if let Some(class) = of.ty.key() {
            let fields = self.heads.get(class).map_or(&[][..], |head| &head.params);
            known.extend(fields.iter().map(|field| field.name.clone()));
            let methods = self.methods.keys().filter(|(of, _)| *of == class);
            known.extend(methods.map(|(_, name)| name.clone()));
        }

        let message = format!("{} has no `{}`", of.ty, name.text);
        if let Some(write) = self.union_hint(of, |ty| {
            Method::of(ty).iter().any(|(method, _)| *method == name.text)
                || self.field_type(ty, &name.text).is_some()
                || ty.key().is_some_and(|key| {
                    self.methods.contains_key(&(key.to_owned(), name.text.clone()))
                })
        }) {
            return self.wrong_type(name.span, message, "check its type first", write);
        }

        if let Some((label, write)) =
            crate::check::values::calls::forms::replaced_method(&of.ty, &name.text)
        {
            return self.wrong_type(name.span, message, label, write.to_owned());
        }

        if matches!(of.ty, Type::Enum(_)) && known.is_empty() {
            let write = "match ...:".to_owned();
            return self.wrong_type(name.span, message, "look at what it holds", write);
        }
        self.unknown(name.span, message, &name.text, known.iter().map(String::as_str));
    }
}
