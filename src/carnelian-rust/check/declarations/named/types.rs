//! Which types a file declares, before anybody asks what is in them.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::Kind;
use crate::program::Param;
use crate::source::Span;
use crate::syntax::tree::{Item, Name};
use crate::types::builtins::ERRORS;
use crate::types::{Named, Type, TypeParam};

impl Checker {
    /// Notes the names of enums and those for other types.
    pub fn type_names(&mut self, items: &[Item]) {
        for item in items {
            self.notes_derives(item);
            match item {
                Item::Enum(one) => {
                    self.free_for_a_type(&one.name);
                    self.written_enums.insert(one.name.text.clone(), one.clone());
                    if self.is_shown_to_python(one.exported.as_ref(), &one.name) {
                        self.pythons.insert(one.name.text.clone());
                    }
                }

                Item::Alias(one) => {
                    self.free_for_a_type(&one.name);
                    self.written_types.insert(one.name.text.clone(), one.ty.clone());
                    if one.distinct {
                        self.distinct.insert(one.name.text.clone());
                    }
                }
                _ => {}
            }
        }

        // What a type has to know about the values of an enum.
        let names: Vec<String> = self.written_enums.keys().cloned().collect();

        for name in names {
            let nature = self.nature_of_enum(&name, &mut Vec::new());
            let ty = Named {
                name: name.clone(),
                members: Vec::new(),
                can_change: nature.can_change,
                is_key: nature.is_key,
                is_plain: nature.is_plain,
            };
            self.enums.insert(name, ty);
        }
    }

    /// Checks that a name does not mean a type of the language.
    pub fn free_for_a_type(&mut self, name: &Name) {
        let text = name.text.as_str();
        if Type::NAMES.contains(&text) || ERRORS.contains(&text) {
            let message = format!("`{text}` is a type of the language");
            self.wrong(Kind::Name, name.span, message);
        }
    }

    /// The type that a file gives another name, if this is one.
    pub fn renamed_type(&mut self, name: &str, span: Span) -> Option<Type> {
        let written = self.written_types.get(name)?.clone();
        if self.renaming.iter().any(|one| one == name) {
            self.wrong(Kind::Type, span, format!("`{name}` would be a name for itself"));
            return Some(Type::Broken);
        }

        self.renaming.push(name.to_owned());
        let ty = self.type_of(&written);
        self.renaming.pop();
        if !self.distinct.contains(name) || ty == Type::Broken {
            return Some(ty);
        }

        if !matches!(ty, Type::Int | Type::Float | Type::Str | Type::Sized(_)) {
            let message = format!("a distinct type holds a number or a str, not {ty}");
            let write = format!("type {name} = {ty}");
            self.wrong_type(written.name.span, message, "give it another name", write);
            return Some(Type::Broken);
        }
        Some(Type::Distinct(name.to_owned(), Box::new(ty)))
    }

    /// The type of the objects of a class, or of the values of an enum, by its name.
    pub fn own_type(&self, name: &str) -> Type {
        if let Some(ty) = self.type_of_key(name) {
            return ty;
        }

        match self.enums.get(name) {
            Some(one) => Type::Enum(Box::new(one.clone())),
            None if self.traits.contains_key(name) => {
                let traits = vec![name.to_owned()];
                Type::Param(Box::new(TypeParam {
                    name: "Self".to_owned(),
                    traits,
                    ..Default::default()
                }))
            }

            None => {
                let Some(class) = self.class_names.get(name) else {
                    return self.rust_type(name, Vec::new()).unwrap_or(Type::Broken);
                };
                let open = self.open_classes.get(name).into_iter().flatten();
                let args = open.map(|one| Type::Param(Box::new(one.clone()))).collect();
                Type::Class(class.clone(), args)
            }
        }
    }

    /// Whether every value of this type would need one of `target` inside of it.
    pub fn needs(&self, ty: &Type, target: &str, seen: &mut Vec<String>) -> bool {
        self.needs_inner(ty, target, seen, true)
    }

    /// Whether every value of this type needs `target` without crossing any `T | None` boundary.
    pub fn needs_direct(&self, ty: &Type, target: &str, seen: &mut Vec<String>) -> bool {
        self.needs_inner(ty, target, seen, false)
    }

    /// Walks fields and tuple parts to detect recursive cycles, optionally crossing `Type::Maybe`.
    fn needs_inner(
        &self,
        ty: &Type,
        target: &str,
        seen: &mut Vec<String>,
        through_maybe: bool,
    ) -> bool {
        let inner = match (ty, through_maybe) {
            (Type::Maybe(_), false) => return false,
            (ty, true) => ty.bare(),
            (ty, false) => ty,
        };

        match inner {
            Type::Tuple(parts) => {
                parts.iter().any(|part| self.needs_inner(part, target, seen, through_maybe))
            }
            ty => {
                let Some(name) = ty.key() else { return false };
                if self.is_apart(name) {
                    return false;
                }
                if name == target {
                    return true;
                }

                if seen.iter().any(|one| one == name) {
                    return false;
                }

                seen.push(name.to_owned());
                let found = self
                    .parts_of_type(name)
                    .iter()
                    .any(|part| self.needs_inner(&part.ty, target, seen, through_maybe));
                seen.pop();
                found
            }
        }
    }

    /// Whether objects of this class stand somewhere else than what holds them.
    fn is_apart(&self, name: &str) -> bool {
        self.by_steps && self.heads.get(name).is_some_and(|head| head.is_class && !head.is_error)
    }

    /// Whether somebody who makes a value of this type needs one of `target` first.
    pub fn needs_first(&self, ty: &Type, target: &str, seen: &mut Vec<String>) -> bool {
        if let Type::Tuple(parts) = ty {
            return parts.iter().any(|part| self.needs_first(part, target, seen));
        }
        let Some(name) = ty.key().filter(|_| !matches!(ty, Type::Maybe(_))) else { return false };
        if name == target || seen.iter().any(|one| one == name) {
            return name == target;
        }

        seen.push(name.to_owned());
        let mut needs =
            |head: &Head| head.params.iter().any(|part| self.needs_first(&part.ty, target, seen));
        let found = match self.variants.get(name) {
            Some(all) => !all.is_empty() && all.iter().all(|(_, head)| needs(head)),
            None => self.heads.get(name).is_some_and(|head| head.is_class && needs(head)),
        };
        seen.pop();
        found
    }

    /// The fields of a class, or the parts of every variant of an enum.
    pub(super) fn parts_of_type(&self, name: &str) -> Vec<Param> {
        let of_class = self.heads.get(name).filter(|head| head.is_class);
        let of_enum = self.variants.get(name).into_iter().flatten().map(|(_, head)| head);
        of_class.into_iter().chain(of_enum).flat_map(|head| head.params.clone()).collect()
    }
}
