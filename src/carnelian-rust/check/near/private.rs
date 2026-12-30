//! What begins with `_`, and stays in its file.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{is_public, Expr};
use crate::source::Span;
use crate::syntax::tree::{Function, Item, Name};
use crate::types::{short, Type};

impl Checker {
    /// Checks that a field or a method is not one that stays in another file.
    pub fn is_of_this_file(&mut self, of: &Type, name: &Name) {
        let own = match of.bare() {
            Type::Any(own, _) => Some(own.as_str()),
            ty => ty.key(),
        };
        let is_private = !is_public(&name.text) && !name.text.starts_with("__");
        if is_private && own.is_some_and(is_far) {
            self.is_kept_there(&name.text, name.span);
        }

        if is_private {
            if let Type::Any(class, true) = of.bare() {
                if is_public(short(class)) && !is_far(class) {
                    self.check_private_on_any(of, class, name);
                }
            }
        }
    }

    /// Refuses a private field or method behind `any Class` in its own file only when its signature
    /// mentions a private type (which Rust cannot place on a `pub trait Any<Class>`).
    fn check_private_on_any(&mut self, of: &Type, class: &str, name: &Name) {
        let mut hidden = self.field_type(of.bare(), &name.text).and_then(|ty| private_type_in(&ty));

        if hidden.is_none() {
            if let Some(head) = self.method_of(of.bare(), &name.text) {
                hidden = head
                    .params
                    .iter()
                    .map(|p| &p.ty)
                    .chain([&head.gives])
                    .find_map(private_type_in)
                    .or_else(|| head.raises.iter().find(|e| !is_public(short(e))).cloned());
            }
        }

        let Some(hidden) = hidden else { return };

        let message = format!(
            "`{}` uses `{}`, which stays in this file and cannot sit on `any {}`",
            name.text,
            short(&hidden),
            short(class)
        );
        let shown = short(&hidden).trim_start_matches('_').to_owned();
        let wrong = Diagnostic::new(Kind::Name, name.span, message).or("show its type", shown).or(
            "or use a public method",
            format!("def {}(self):", name.text.trim_start_matches('_')),
        );
        self.found.push(wrong);
    }

    /// Checks that a call from another file gives a new object nothing that stays in the file of its class.
    pub fn gives_nothing_hidden(
        &mut self,
        class: &str,
        head: &Head,
        left_out: &[usize],
        args: &[Expr],
    ) {
        if !is_far(class) || head.is_error {
            return;
        }
        for (at, (field, arg)) in head.params.iter().zip(args).enumerate() {
            if field.is_hidden() && !left_out.contains(&at) {
                self.is_kept_there(&field.name, arg.span);
            }
        }
    }

    /// Says that a name stays in its file.
    fn is_kept_there(&mut self, name: &str, span: Span) {
        let message = format!("`{name}` stays in its file, because it begins with `_`");
        let shown = name.trim_start_matches('_').to_owned();
        let wrong = Diagnostic::new(Kind::Name, span, message).or("show it to other files", shown);
        self.found.push(wrong);
    }

    /// Checks that what other files may use has nothing to do with a type that they may not.
    pub fn shows_no_private_type(&mut self, item: &Item) {
        let name = item.name();
        if !is_public(&name.text) {
            return;
        }

        match item {
            Item::Function(_) => {
                let head = self.heads.get(&name.text).cloned();
                head.iter().for_each(|head| self.head_shows_none(name, head));
            }
            Item::Class(class) => {
                self.fields_show_none(name);
                self.consts_show_none(name, &class.consts);
                self.methods_show_none(name, &class.methods);
            }

            Item::Trait(one) => self.methods_show_none(name, &one.methods),
            Item::Enum(one) => {
                let heads = self.variants.get(&name.text).cloned().unwrap_or_default();
                for (variant, (_, head)) in one.variants.iter().zip(&heads) {
                    self.head_shows_none(&variant.name, head);
                }
                self.consts_show_none(name, &one.consts);
                self.methods_show_none(name, &one.methods);
            }

            Item::Const(_) => {
                let ty = self.consts.get(&name.text).map(|one| one.value.ty.clone());
                ty.iter().for_each(|ty| self.type_shows_none(name, ty));
            }
            Item::Alias(one) => {
                let ty = self.type_of(&one.ty);
                self.type_shows_none(name, &ty);
            }
            Item::Implement(_) => {}
        }
    }

    /// The same for the fields of a class, and for what makes one.
    fn fields_show_none(&mut self, class: &Name) {
        let Some(head) = self.heads.get(&class.text).cloned() else {
            return;
        };
        if let Some(maker) = &head.makes {
            self.head_shows_none(class, maker);
        }

        let is_made_of = |name: &str, is_hidden: bool| {
            is_public(name) || head.makes.is_none() && (head.is_error || !is_hidden)
        };
        for field in head.params.iter().filter(|one| is_made_of(&one.name, one.is_hidden())) {
            let span = field.span.unwrap_or(class.span);
            let name = match is_public(&field.name) {
                true => &field.name,
                false => &class.text,
            };
            self.type_shows_none(&Name { text: name.clone(), span }, &field.ty);
        }
    }

    /// The same for the public constants of a class or an enum.
    fn consts_show_none(&mut self, of: &Name, consts: &[crate::syntax::tree::Const]) {
        for one in consts.iter().filter(|one| is_public(&one.name.text)) {
            let key = (of.text.clone(), one.name.text.clone());
            let ty = self.class_consts.get(&key).map(|found| found.value.ty.clone());
            ty.iter().for_each(|ty| self.type_shows_none(&one.name, ty));
        }
    }

    /// The same for the methods of the type `of` that others may call.
    fn methods_show_none(&mut self, of: &Name, methods: &[Function]) {
        let is_shown = |name: &str| is_public(name) || name.starts_with("__");
        for method in methods.iter().filter(|one| is_shown(&one.name.text)) {
            let key = (of.text.clone(), method.name.text.clone());
            let head = self.methods.get(&key).cloned();
            head.iter().for_each(|head| self.head_shows_none(&method.name, head));
        }
    }

    /// The same for what a function takes, gives and raises.
    fn head_shows_none(&mut self, name: &Name, head: &Head) {
        let open = head.generics.iter().cloned().map(|one| Type::Param(Box::new(one)));
        let types = head.params.iter().map(|one| one.ty.clone()).chain([head.gives.clone()]);
        types.chain(open).for_each(|ty| self.type_shows_none(name, &ty));

        let error = head.raises.iter().find(|error| !is_public(short(error)));
        if let Some(error) = error {
            self.shows_private(name, error);
        }
    }

    /// The same for one type.
    fn type_shows_none(&mut self, name: &Name, ty: &Type) {
        let mut found = None;
        ty.mapped(&mut |one| {
            let names: Vec<&String> = match &one {
                Type::Class(name, _) => vec![&name.path],
                Type::Any(name, _) | Type::Distinct(name, _) => vec![name],
                Type::Enum(of) => vec![&of.name],
                Type::Param(of) => of.traits.iter().collect(),
                _ => Vec::new(),
            };

            if let Some(name) = names.into_iter().find(|name| !is_public(short(name))) {
                found.get_or_insert_with(|| name.clone());
            }
            one
        });
        found.iter().for_each(|found| self.shows_private(name, found));
    }

    /// Says that something shows a type which stays in this file.
    fn shows_private(&mut self, name: &Name, ty: &str) {
        let (name, span, ty) = (&name.text, name.span, short(ty));
        let message = format!("`{name}` is for every file, and `{ty}` stays in this one");
        let public = ty.trim_start_matches('_').to_owned();
        let wrong = Diagnostic::new(Kind::Name, span, message);
        let wrong = wrong.or("let both stay", format!("_{name}"));
        self.found.push(wrong.or("show both", public));
    }
}

/// First private type name referenced inside `ty`, if any.
fn private_type_in(ty: &Type) -> Option<String> {
    let mut found = None;
    ty.clone().mapped(&mut |one| {
        let names: Vec<&String> = match &one {
            Type::Class(name, _) => vec![&name.path],
            Type::Any(name, _) | Type::Distinct(name, _) => vec![name],
            Type::Enum(of) => vec![&of.name],
            Type::Param(of) => of.traits.iter().collect(),
            _ => Vec::new(),
        };

        if let Some(name) = names.into_iter().find(|name| !is_public(short(name))) {
            found.get_or_insert_with(|| name.clone());
        }
        one
    });
    found
}

/// Whether something has its name in another file of the program.
fn is_far(name: &str) -> bool {
    name.contains("::") && !name.starts_with("::")
}
