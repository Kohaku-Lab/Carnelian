//! Classes with their fields and methods.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::Kind;
use crate::program::{Class, Default, Expr, ExprKind, Function, MethodKind, Mode, Param};
use crate::syntax::tree::{self, Item};
use crate::syntax::write_param;
use crate::types::Type;

impl Checker {
    /// Notes the name of a class as a type.
    pub fn class_name(&mut self, item: &Item) {
        let Item::Class(tree::Class { exported, name, bases, .. }) = item else {
            return;
        };

        self.free_for_a_type(name);
        self.classes.insert(name.text.clone());
        if self.is_shown_to_python(exported.as_ref(), name) {
            self.pythons.insert(name.text.clone());
        }
        if self.is_error(bases) {
            self.errors.insert(name.text.clone());
        }
    }

    /// What a class holds. An error without fields holds a message.
    pub fn class_head(&mut self, class: &tree::Class) -> Head {
        let is_error = self.errors.contains(&class.name.text);
        let generics = self.open_classes.get(&class.name.text).cloned().unwrap_or_default();
        let is_made = class.maker.is_some();
        let prev_owner =
            self.checking_owner.replace((class.name.text.clone(), class.name.span.start));
        let mut params =
            self.with_open(&generics, |checker| checker.params(&class.fields, "fields", is_made));
        self.checking_owner = prev_owner;
        // An object keeps what it is made of, so nothing of that is only lent.
        params.iter_mut().for_each(|field| field.is_open = false);
        let mut written: Vec<String> = class.fields.iter().map(write_param).collect();

        if is_error && params.is_empty() {
            let (ty, span) = (Type::Str, class.name.span);
            let value = Expr { kind: ExprKind::Text(String::new()), ty: Type::Str, span };
            let default = Some(Default { value, written: "\"\"".to_owned() });
            let mode = Mode::Read;
            let name = "message".to_owned();

            params.push(Param {
                mode,
                passing: crate::program::Passing::Either,
                name,
                ty,
                is_open: false,
                boxed: false,
                default,
                span: None,
            });
            written.push("message: str".to_owned());
        }

        let gives = self.own_type(&class.name.text);
        let makes = class.maker.as_ref().map(|maker| {
            let prev =
                self.checking_owner.replace((class.name.text.clone(), maker.name.span.start));
            let head = self.with_open(&generics, |checker| checker.function_head(maker));
            self.checking_owner = prev;
            Box::new(Head { gives: gives.clone(), generics: generics.clone(), ..head })
        });

        Head {
            params,
            written,
            gives,
            generics,
            makes,
            is_class: true,
            is_error,
            ..Head::default()
        }
    }

    /// Notes what the methods of the class or the enum `of` take and give.
    pub fn method_heads(
        &mut self,
        of: &tree::Name,
        fields: &[tree::Param],
        methods: &[tree::Function],
    ) {
        for method in methods {
            let name = &method.name;
            let key = (of.text.clone(), name.text.clone());

            let is_field = fields.iter().any(|field| field.name.text == name.text);
            if is_field || self.methods.contains_key(&key) {
                let message = format!("`{}` has another `{}`", of.text, name.text);
                self.wrong(Kind::Name, name.span, message);
            }

            let prev = self.checking_owner.replace((of.text.clone(), name.span.start));
            let mut head = self.function_head(method);
            self.checking_owner = prev;
            head.method_kind = method.method_kind;
            head.receiver = self.receiver(method);
            self.is_special(of, method, &head);
            self.raises_nothing(method);
            if method.is_added && method.is_copy {
                self.above_methods.insert(key.clone());
            }
            self.methods.entry(key).or_insert(head);
        }
    }

    /// What a method may do with its receiver, checking `@staticmethod` and `@classmethod` rules.
    fn receiver(&mut self, method: &tree::Function) -> Option<Mode> {
        let (name, span) = (&method.name.text, method.name.span);
        if method.method_kind != MethodKind::Instance
            && name.starts_with("__")
            && name.ends_with("__")
        {
            let mark = match method.method_kind {
                MethodKind::Static => "@staticmethod",
                _ => "@classmethod",
            };

            let message = format!("`{name}` cannot have `{mark}`");
            self.wrong_type(
                span,
                message,
                "leave out the decorator",
                format!("def {name}(self, ...):"),
            );
            return None;
        }

        match method.method_kind {
            MethodKind::Static => self.static_receiver(method),
            MethodKind::Class => self.class_receiver(method),
            MethodKind::Instance => self.instance_receiver(method),
        }
    }

    /// Checks that a `@staticmethod` has neither `self` nor `cls`.
    fn static_receiver(&mut self, method: &tree::Function) -> Option<Mode> {
        if let Some(receiver) = &method.receiver {
            let word = if receiver.is_cls { "cls" } else { "self" };
            let message = format!("a `@staticmethod` takes no `{word}`");
            let write = format!("def {}(...):", method.name.text);
            self.wrong_type(receiver.span, message, "leave it out", write);
        }
        None
    }

    /// Checks that a `@classmethod` begins with a plain untyped `cls`.
    fn class_receiver(&mut self, method: &tree::Function) -> Option<Mode> {
        let (name, span) = (&method.name.text, method.name.span);
        let write = format!("def {name}(cls, ...):");

        match &method.receiver {
            Some(receiver) if receiver.is_cls && receiver.mode == Mode::Read => {}
            Some(receiver) if receiver.is_cls => {
                let message = "`cls` never changes, so it takes no `mutable` or `take`".to_owned();
                self.wrong_type(receiver.span, message, "write `cls` alone", write);
            }
            Some(receiver) => {
                let message = "a `@classmethod` begins with `cls`, not `self`".to_owned();
                self.wrong_type(receiver.span, message, "begin with `cls`", write);
            }

            None if method.params.first().is_some_and(|p| p.name.text == "cls") => {
                let param = &method.params[0];
                let message = "`cls` takes no type".to_owned();
                self.wrong_type(param.ty.name.span, message, "leave out the type", write);
            }
            None => {
                let message = format!("`{name}` is a `@classmethod`, and does not say `cls`");
                self.wrong_type(span, message, "begin with it", write);
            }
        }
        None
    }

    /// Checks that an instance method begins with `self` or `mutable self`.
    fn instance_receiver(&mut self, method: &tree::Function) -> Option<Mode> {
        let (name, span) = (&method.name.text, method.name.span);
        let (message, write) = match &method.receiver {
            Some(r) if r.is_cls => {
                let message = format!("`{name}` takes `cls`, which needs `@classmethod`");
                self.wrong_type(r.span, message, "add above it", "@classmethod".to_owned());
                return Some(Mode::Read);
            }
            Some(r) if r.mode != Mode::Take => return Some(r.mode),
            Some(_) => {
                let message = "an object stays where it is when a method is called".to_owned();
                (message, format!("def {name}(self):"))
            }

            None => {
                let message = format!("`{name}` belongs to an object, and does not say `self`");
                (message, format!("def {name}(self, ...):"))
            }
        };

        self.wrong_type(span, message, "begin with it", write);
        Some(Mode::Read)
    }

    /// Marks optional fields that break a recursive type cycle (or inherit a boxed parent field).
    pub fn mark_boxed_fields(&mut self, module: &tree::Module, heads: &mut [Option<Head>]) {
        for (item, head) in module.items.iter().zip(heads.iter_mut()) {
            let (tree::Item::Class(class), Some(head)) = (item, head.as_mut()) else { continue };
            let name = &class.name.text;
            for field in &mut head.params {
                let is_cycle = matches!(field.ty, Type::Maybe(_))
                    && self.needs(&field.ty, name, &mut vec![name.clone()]);
                if is_cycle {
                    field.boxed = true;
                }
            }

            if let Some(stored) = self.heads.get_mut(name) {
                stored.params = head.params.clone();
            }
        }

        // Propagate boxing down inheritance so `Any<Parent>` field signatures stay identical.
        for (item, head) in module.items.iter().zip(heads.iter_mut()) {
            let (tree::Item::Class(class), Some(head)) = (item, head.as_mut()) else { continue };
            let name = &class.name.text;
            let mut changed = false;

            for field in &mut head.params {
                if !field.boxed && self.parent_field_boxed(name, &field.name) {
                    field.boxed = true;
                    changed = true;
                }
            }
            if changed {
                if let Some(stored) = self.heads.get_mut(name) {
                    stored.params = head.params.clone();
                }
            }
        }
    }

    /// Whether any ancestor class of `class` stores `field` as `Option<Box<T>>`.
    fn parent_field_boxed(&self, class: &str, field: &str) -> bool {
        let mut parent = self.parents.get(class).map(String::as_str);
        while let Some(above) = parent {
            if let Some(head) = self.heads.get(above) {
                if head.params.iter().any(|one| one.name == field && one.boxed) {
                    return true;
                }
            }
            parent = self.parents.get(above).map(String::as_str);
        }
        false
    }

    /// A class with its fields and methods.
    pub fn class(&mut self, class: &tree::Class, head: Head) -> Class {
        let name = class.name.text.clone();

        let bad_cycle = head.params.iter().any(|field| {
            self.needs_direct(&field.ty, &name, &mut vec![name.clone()])
                || (!field.boxed && self.needs(&field.ty, &name, &mut vec![name.clone()]))
        });
        if bad_cycle {
            let message = format!("a `{name}` would hold a `{name}`, and that one another");
            let wrong = crate::diagnostics::Diagnostic::new(Kind::Type, class.name.span, message)
                .or("make it optional", format!("{name} | None"))
                .or("hold any number of them", format!("list[{name}]"));
            self.found.push(wrong);
        }

        let (generics, makes) = (head.generics.clone(), head.makes.clone());
        let (methods, maker) = self.with_open(&generics, |checker| {
            let methods = checker.methods_of(&name, &class.methods);
            let maker = class.maker.as_ref().zip(makes);
            // The class says already what is open in it.
            let maker = maker.map(|(maker, head)| (maker, Head { generics: Vec::new(), ..*head }));
            (methods, maker.map(|(maker, head)| checker.function(maker, head, Some(&name))))
        });

        let (is_error, span) = (head.is_error, class.name.span);
        let is_python = self.pythons.contains(&name);
        let doc = class.doc.clone();
        let derives = self.data_derives(&class.name, &class.derives);
        let kept = self.kept.get(&name).cloned().unwrap_or_default();
        let parent = self.parents.get(&name).cloned();
        let (is_equal, says) = (self.has_equal_when_chosen(&name), self.says(&name));
        let consts = self.consts_of(&name, &class.consts);

        Class {
            name,
            doc,
            is_error,
            is_python,
            releases: class.releases,
            generics,
            derives,
            kept,
            parent,

            consts,
            fields: head.params,
            maker,
            methods,
            is_equal,
            says,
            span,
        }
    }

    /// The methods of a class or an enum with their bodies.
    pub fn methods_of(&mut self, of: &str, written: &[tree::Function]) -> Vec<Function> {
        let mut methods = Vec::new();
        for method in written {
            let key = (of.to_owned(), method.name.text.clone());
            let Some(head) = self.methods.get(&key).cloned() else {
                continue;
            };

            // What is wrong in a same-file copied method was said on the parent.
            // Errors in foreign copied methods or copied classmethods (where `cls` binds to `of`)
            // can happen only here and must be kept.
            let found = self.found.len();
            let mut made = self.function(method, head, Some(of));
            let keep =
                self.is_copied_span(method.name.span) || method.method_kind == MethodKind::Class;

            if method.is_copy && !keep {
                self.found.truncate(found);
            }
            made.contract = self.contract_of(of, &method.name.text);
            methods.push(made);
        }
        methods
    }

    /// The trait of the program that a method of a type is for, if it is for one.
    pub fn contract_of(&self, of: &str, method: &str) -> Option<String> {
        let mut kept = self.kept.get(of)?.iter();
        kept.find(|name| self.methods.contains_key(&((*name).clone(), method.to_owned()))).cloned()
    }
}
