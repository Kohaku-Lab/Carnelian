//! Closed unions and the variants that hold their values.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::Kind;
use crate::program::{Enum, Mode, Param, Variant};
use crate::source::Span;
use crate::syntax::tree::TypeName;
use crate::types::{Named, Type};

impl Checker {
    /// The same union for every ordering of its members.
    pub fn union_type(&mut self, written: &TypeName) -> Type {
        let mut members = Vec::new();
        for arg in &written.args {
            let ty = self.type_of(arg);
            match &ty {
                Type::Broken => return Type::Broken,
                Type::Enum(one) if !one.members.is_empty() => members.extend(one.members.clone()),
                kind if kind.union_member() => members.push(ty),

                _ => {
                    self.wrong(
                        Kind::Type,
                        arg.name.span,
                        format!("use an enum to include {ty} in a union"),
                    );
                    return Type::Broken;
                }
            }
        }

        self.closed_union(members, written.name.span)
    }

    /// A union of checked types, including one inferred from the values of a template.
    pub fn closed_union(&mut self, mut members: Vec<Type>, span: Span) -> Type {
        members.sort_by_cached_key(|ty| (ty.key().map(|_| ty.tag()), ty.clone()));
        let tags: Vec<_> = members.iter().map(Type::tag).collect();
        for (i, tag) in tags.iter().enumerate() {
            if tags[..i].contains(tag) {
                self.wrong(Kind::Type, span, format!("the union names {} twice", members[i]));
                return Type::Broken;
            }
        }

        let one = Named {
            name: tags.join("Or"),
            is_plain: members.iter().all(Type::is_plain),
            is_key: members.iter().all(Type::is_key),
            can_change: members.iter().any(Type::can_change),
            members,
        };
        let ty = Type::Enum(Box::new(one));
        self.note_union(&ty, span);
        ty
    }

    /// Registers the tuple variant of each alternative for case analysis and sharing.
    pub fn note_union(&mut self, ty: &Type, span: Span) {
        let Some(one) = ty.union() else { return };
        if let Some((before, _)) = self.unions.get(&one.name) {
            if before != ty {
                self.wrong(Kind::Type, span, format!("{before} and {ty} both need `{}`", one.name));
            }
            return;
        }

        if self.classes.contains(&one.name) || self.enums.contains_key(&one.name) {
            self.wrong(Kind::Name, span, format!("{ty} needs the name `{}`", one.name));
            return;
        }

        let heads = one.members.iter().map(|member| {
            let field = Param {
                name: "0".to_owned(),
                mode: Mode::Read,
                ty: member.clone(),
                is_view: false,
                boxed: false,
                is_open: false,
                passing: Default::default(),
                default: None,
                span: None,
            };

            let head =
                Head { params: vec![field], gives: ty.clone(), is_class: true, ..Head::default() };
            (member.tag(), head)
        });
        self.variants.insert(one.name.clone(), heads.collect());
        self.unions.insert(one.name.clone(), (ty.clone(), span));
    }

    /// The enums that this module needs for its unions.
    pub fn union_enums(&self) -> Vec<Enum> {
        self.unions
            .iter()
            .map(|(name, (ty, span))| {
                let variants = self.variants[name].iter().map(|(name, head)| Variant {
                    name: name.clone(),
                    parts: head.params.clone(),
                    span: *span,
                });

                // A key has it anyway.
                let has_eq = !ty.is_key() && self.has_equal(ty) && self.has_eq(ty);
                let derives = if has_eq { vec!["Eq".to_owned()] } else { Vec::new() };

                Enum {
                    name: name.clone(),
                    derives,
                    ty: ty.clone(),
                    span: *span,
                    is_equal: self.has_equal(ty),
                    variants: variants.collect(),
                    ..Enum::default()
                }
            })
            .collect()
    }
}
