//! Classes and their fields.

use std::collections::HashSet;

use crate::check::checker::{Checker, Head};
use crate::diagnostics::Kind;
use crate::program::Class;
use crate::syntax::tree::{self, Item};
use crate::syntax::write_param;
use crate::types::Type;

impl Checker {
    /// Notes the name of a class as a type.
    pub fn class_name(&mut self, item: &Item) {
        let Item::Class(tree::Class { name, .. }) = item else {
            return;
        };

        if Type::NAMES.contains(&name.text.as_str()) {
            let message = format!("`{}` is a type of the language", name.text);
            self.wrong(Kind::Name, name.span, message);
        }
        self.classes.insert(name.text.clone());
    }

    /// What a class holds.
    pub fn class_head(&mut self, class: &tree::Class) -> Head {
        Head {
            params: self.params(&class.fields, "fields"),
            written: class.fields.iter().map(write_param).collect(),
            gives: Type::Class(class.name.text.clone()),
            is_class: true,
        }
    }

    /// A class with its fields.
    pub fn class(&mut self, class: &tree::Class, head: Head) -> Class {
        let name = class.name.text.clone();

        if self.holds_itself(&name) {
            let message = format!("a `{name}` would hold a `{name}`, and that one another");
            let write = format!("list[{name}]");
            self.wrong_type(class.name.span, message, "hold any number of them", write);
        }

        Class { name, fields: head.params, span: class.name.span }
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
