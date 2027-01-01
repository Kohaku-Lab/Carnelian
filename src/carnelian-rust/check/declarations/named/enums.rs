//! Enums: what each variant holds, and how a value is made.

use std::collections::HashSet;

use crate::check::checker::{Checker, Head};
use crate::check::declarations::Choice;
use crate::check::values::Given;
use crate::diagnostics::Kind;
use crate::program::{Enum, Expr, ExprKind, Variant};
use crate::source::Span;
use crate::syntax::tree;
use crate::syntax::write_param;
use crate::types::Type;

// What an enum is.
impl Checker {
    /// Notes what the variants of an enum hold.
    pub fn enum_heads(&mut self, one: &tree::Enum) {
        let gives = self.own_type(&one.name.text);
        let (mut names, mut heads) = (HashSet::new(), Vec::new());

        for variant in &one.variants {
            let name = &variant.name;
            if !names.insert(name.text.as_str()) {
                let message = format!("`{}` has another `{}`", one.name.text, name.text);
                self.wrong(Kind::Name, name.span, message);
            }

            let head = Head {
                params: self.params(&variant.parts, "fields", false),
                written: variant.parts.iter().map(write_param).collect(),
                gives: gives.clone(),
                is_class: true,
                ..Head::default()
            };
            heads.push((name.text.clone(), head));
        }

        for method in &one.methods {
            let name = &method.name;
            if names.contains(name.text.as_str()) {
                let message =
                    format!("`{}` is already a variant of `{}`", name.text, one.name.text);
                let other = format!("{}_value", name.text);
                self.wrong_type(name.span, message, "rename the method", other);
            }
        }

        if heads.is_empty() {
            let message = format!("nothing is a `{}`, because it has no variants", one.name.text);
            self.wrong(Kind::Type, one.name.span, message);
        }
        self.variants.insert(one.name.text.clone(), heads);
    }

    /// An enum with its methods.
    pub fn enumeration(&mut self, one: &tree::Enum) -> Enum {
        let name = one.name.text.clone();
        let ty = self.own_type(&name);
        self.can_be_made(one, &ty);

        let methods = self.methods_of(&name, &one.methods);

        let heads = self.variants.get(&name).cloned().unwrap_or_default();
        let variants = one.variants.iter().zip(heads).map(|(variant, (name, head))| Variant {
            name,
            parts: head.params,
            span: variant.name.span,
        });
        let variants = variants.collect();

        let (doc, span) = (one.doc.clone(), one.name.span);
        let is_python = self.pythons.contains(&name);
        let derives = self.data_derives(&one.name, &one.derives);
        let kept = self.kept.get(&name).cloned().unwrap_or_default();
        let consts = self.consts_of(&name, &one.consts);

        Enum {
            is_equal: self.has_equal(&ty),
            says: self.says(&name),
            name,
            doc,
            is_python,
            derives,
            kept,

            consts,
            variants,
            methods,
            ty,
            span,
        }
    }

    /// Checks that a value of an enum has an end. One right inside of another stands on its own.
    fn can_be_made(&mut self, one: &tree::Enum, ty: &Type) {
        let name = &one.name.text;
        let mut heads = self.variants.get(name).cloned().unwrap_or_default();

        for (variant, (_, head)) in one.variants.iter().zip(&mut heads) {
            for (written, part) in variant.parts.iter().zip(&mut head.params) {
                if part.ty == *ty || !self.needs(&part.ty, name, &mut Vec::new()) {
                    continue;
                }

                let message = format!("`{name}` holds itself here, by way of {}", part.ty);
                let write = format!("list[{name}]");
                self.wrong_type(written.name.span, message, "hold any number of them", write);
                part.ty = Type::Broken;
            }
        }

        let is_endless = |head: &Head| head.params.iter().any(|part| part.ty == *ty);
        if !heads.is_empty() && heads.iter().all(|(_, head)| is_endless(head)) {
            let message = format!("every `{name}` would hold another one, without an end");
            self.wrong(Kind::Type, one.name.span, message);
        }
        self.variants.insert(name.clone(), heads);
    }
}

// How a value of one is made.
impl Checker {
    /// What a variant of an enum takes. When there is none with this name, that is said.
    pub fn variant_head(&mut self, of: &str, name: &tree::Name) -> Option<Head> {
        let heads = self.variants.get(of).map(Vec::as_slice).unwrap_or_default();
        if let Some((_, head)) = heads.iter().find(|(one, _)| *one == name.text) {
            return Some(head.clone());
        }

        if self.rust_variant(of, &name.text) {
            let why = self.type_at(of).and_then(|ty| ty.unavailable.get(&name.text));
            let why =
                why.map_or("its field type cannot be represented in Carnelian", String::as_str);
            let message = format!("`{}.{}` cannot be used: {why}", self.name_of(of), name.text);
            self.wrong(Kind::Type, name.span, message);
            return None;
        }

        let known: Vec<String> = heads.iter().map(|(name, _)| name.clone()).collect();
        let message = format!("`{}` has no `{}`", self.own_type(of), name.text);
        self.unknown(name.span, message, &name.text, known.iter().map(String::as_str));
        None
    }

    /// `of.name` or `of.name(args)`, one of the enum `of`. `whole` is how the program says it.
    pub fn variant(
        &mut self,
        of: &str,
        name: &tree::Name,
        args: Option<&[tree::Arg]>,
        whole: &tree::Expr,
    ) -> (ExprKind, Type) {
        let Some(head) = self.variant_head(of, name) else {
            return self.not_called(args.unwrap_or(&[]));
        };

        // It has brackets when it holds something.
        let written = format!("{}.{}", self.own_type(of), name.text);
        if head.params.is_empty() && args.is_some() {
            let message = format!("`{written}` holds nothing");
            self.wrong_type(whole.span, message, "it stands alone", written);
            return (ExprKind::Broken, head.gives);
        }

        if !head.params.is_empty() && args.is_none() {
            let message = format!("`{written}` holds something, and this does not say what");
            let write = format!("{written}({})", head.written.join(", "));
            self.wrong_type(whole.span, message, "what it takes", write);
            return (ExprKind::Broken, head.gives);
        }

        let key = (Some(of.to_owned()), name.text.clone());
        let args = args.unwrap_or(&[]);
        let choice = Choice { input: self.variant_input(&head, args), ..Choice::default() };
        let Given { args, waiting, .. } = self.arguments(&key, &head, choice, args, whole.span);
        let kind = ExprKind::Variant { of: of.to_owned(), name: name.text.clone(), args };
        self.called(kind, &head, waiting, whole)
    }

    /// The enum that a value names, unless the name means something else here.
    pub fn enum_named(&self, value: &tree::Expr) -> Option<String> {
        let tree::ExprKind::Name(name) = &value.kind else {
            return None;
        };

        let is_free = self.meaning(name).is_none();
        self.enums.get(&self.full(name)).filter(|_| is_free).map(|one| one.name.clone())
    }

    /// Says that a value cannot decide anything, because every one of its type counts as true.
    pub fn is_always_true(&mut self, value: &Expr, span: Span) -> Expr {
        let what = match &value.ty {
            Type::Tuple(_) => "a tuple".to_owned(),
            ty => format!("a `{ty}`"),
        };
        self.wrong(Kind::Type, span, format!("{what} is always true"));
        self.broken_at(span)
    }
}
