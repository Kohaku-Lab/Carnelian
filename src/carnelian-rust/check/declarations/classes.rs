//! Classes and their fields.

use std::collections::HashSet;

use crate::check::checker::{Checker, Head};
use crate::diagnostics::Kind;
use crate::program::{Class, Expr, ExprKind, Param};
use crate::syntax::tree::{self, Item};
use crate::syntax::write_param;
use crate::types::builtins::ERRORS;
use crate::types::Type;

impl Checker {
    /// Notes the name of a class as a type.
    pub fn class_name(&mut self, item: &Item) {
        let Item::Class(tree::Class { name, base, .. }) = item else {
            return;
        };

        let text = name.text.as_str();
        if Type::NAMES.contains(&text) || ERRORS.contains(&text) {
            let message = format!("`{}` is a type of the language", name.text);
            self.wrong(Kind::Name, name.span, message);
        }
        self.classes.insert(name.text.clone());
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
            let default = Some(Expr { kind: ExprKind::Text(String::new()), ty: Type::Str, span });
            params.push(Param { name: "message".to_owned(), ty, default });
            written.push("message: str".to_owned());
        }

        let gives = Type::Class(class.name.text.clone());
        Head { params, written, gives, raises: Vec::new(), is_class: true, is_error }
    }

    /// A class with its fields.
    pub fn class(&mut self, class: &tree::Class, head: Head) -> Class {
        let name = class.name.text.clone();

        if self.holds_itself(&name) {
            let message = format!("a `{name}` would hold a `{name}`, and that one another");
            let write = format!("list[{name}]");
            self.wrong_type(class.name.span, message, "hold any number of them", write);
        }

        Class { name, is_error: head.is_error, fields: head.params, span: class.name.span }
    }

    /// Whether every object of a class would need another one of it inside.
    fn holds_itself(&self, class: &str) -> bool {
        let mut seen = HashSet::new();
        let mut open = vec![class];

        while let Some(name) = open.pop() {
            for field in self.heads.get(name).map_or(&[][..], |head| &head.params) {
                match &field.ty {
                    Type::Class(inner) if inner == class => return true,
                    Type::Class(inner) if seen.insert(inner) => open.push(inner),
                    _ => {}
                }
            }
        }

        false
    }
}
