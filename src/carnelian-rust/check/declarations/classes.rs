//! Classes with their fields and methods.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::Kind;
use crate::program::{Class, Default, Expr, ExprKind, Mode, Param};
use crate::syntax::tree::{self, Item};
use crate::syntax::write_param;
use crate::types::Type;

impl Checker {
    /// Notes the name of a class as a type.
    pub fn class_name(&mut self, item: &Item) {
        let Item::Class(tree::Class { name, base, .. }) = item else {
            return;
        };

        self.free_for_a_type(name);
        self.classes.insert(name.text.clone());
        if self.is_python(item.marks(), name) {
            self.pythons.insert(name.text.clone());
        }
        if self.is_error(base.as_ref()) {
            self.errors.insert(name.text.clone());
        }
    }

    /// What a class holds. An error without fields holds a message.
    pub fn class_head(&mut self, class: &tree::Class) -> Head {
        let is_error = self.errors.contains(&class.name.text);
        let mut params = self.params(&class.fields, "fields");
        let mut written: Vec<String> = class.fields.iter().map(write_param).collect();

        if is_error && params.is_empty() {
            let (ty, span) = (Type::Str, class.name.span);
            let value = Expr { kind: ExprKind::Text(String::new()), ty: Type::Str, span };
            let default = Some(Default { value, written: "\"\"".to_owned() });
            let mode = Mode::Read;
            params.push(Param { mode, name: "message".to_owned(), ty, default, span: None });
            written.push("message: str".to_owned());
        }

        let gives = Type::Class(class.name.text.clone());
        let (receiver, raises) = (None, Vec::new());
        Head { params, receiver, written, gives, raises, is_class: true, is_error }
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
            if name.text.starts_with("__") {
                let message = format!("`{}` has no special meaning yet", name.text);
                self.wrong(Kind::Name, name.span, message);
            }

            let mut head = self.function_head(method);
            head.receiver = self.receiver(method);
            self.methods.entry(key).or_insert(head);
        }
    }

    /// What a method may do with its `self`. When it has none, that is said.
    fn receiver(&mut self, method: &tree::Function) -> Option<Mode> {
        let (name, span) = (&method.name.text, method.name.span);

        let (message, write) = match &method.receiver {
            Some(receiver) if receiver.mode != Mode::Take => return Some(receiver.mode),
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

    /// A class with its fields and methods.
    pub fn class(&mut self, class: &tree::Class, head: Head) -> Class {
        let name = class.name.text.clone();

        let mut seen = vec![name.clone()];
        if head.params.iter().any(|field| self.needs(&field.ty, &name, &mut seen)) {
            let is_maybe = head.params.iter().any(|field| matches!(field.ty, Type::Maybe(_)));
            let message = match is_maybe {
                true => format!("a `{name}` cannot hold a `{name} | None` so far"),
                false => format!("a `{name}` would hold a `{name}`, and that one another"),
            };
            let write = format!("list[{name}]");
            self.wrong_type(class.name.span, message, "hold any number of them", write);
        }

        let mut methods = Vec::new();
        for method in &class.methods {
            let key = (name.clone(), method.name.text.clone());
            if let Some(head) = self.methods.get(&key).cloned() {
                methods.push(self.function(method, head, Some(&name)));
            }
        }

        let (is_error, span) = (head.is_error, class.name.span);
        let is_python = self.pythons.contains(&name);
        let doc = class.doc.clone();
        Class { name, doc, is_error, is_python, fields: head.params, methods, span }
    }
}
