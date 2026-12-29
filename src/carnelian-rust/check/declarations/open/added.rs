//! `implement int:` and `implement Shape for str:`, which add methods to a type of the language or a crate.
//!
//! The methods of such a type are known under `::int` or `::regex::Regex`, which is no name of a file.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::Added;
use crate::syntax::tree::{Function, Implement, Name};
use crate::types::builtins::Method;
use crate::types::{short, Type};

/// The types of the language that can get methods.
const TYPES: [(&str, Type); 5] = [
    ("::bool", Type::Bool),
    ("::bytes", Type::Bytes),
    ("::float", Type::Float),
    ("::int", Type::Int),
    ("::str", Type::Str),
];

impl Checker {
    /// The name under which the methods of a type are known.
    pub fn key_of(&self, ty: &Type) -> Option<String> {
        if let Some(key) = ty.key() {
            return Some(key.to_owned());
        }
        match ty {
            Type::Rust(one) => Some(format!("::{}", one.path)),
            ty => TYPES.iter().find(|(_, one)| one == ty).map(|(key, _)| (*key).to_owned()),
        }
    }

    /// The type that is known under such a name, if that is of no file.
    pub fn type_of_key(&self, key: &str) -> Option<Type> {
        let path = key.strip_prefix("::")?;
        let known = TYPES.iter().find(|(one, _)| *one == key).map(|(_, ty)| ty.clone());
        known.or_else(|| self.rust_type(path, Vec::new()))
    }

    /// Notes the methods that a type which is not of this file gets here.
    pub fn implements_far(&mut self, one: &Implement) {
        let Some((key, ty)) = self.far_type(one) else {
            return;
        };

        for method in &one.methods {
            let (name, span) = (&method.name.text, method.name.span);
            if method.method_kind != crate::program::MethodKind::Instance {
                let mark = match method.method_kind {
                    crate::program::MethodKind::Static => "@staticmethod",
                    _ => "@classmethod",
                };

                let message = format!("`implement {ty}` cannot have `{mark}`");
                let write = format!("def {name}(...):");
                self.wrong_type(span, message, "write a function instead", write);
                continue;
            }

            if name.starts_with("__") {
                let message = format!("the language itself knows what `{name}` is for {ty}");
                self.wrong(Kind::Name, span, message);
            } else if Method::named(&ty, name).is_some() || self.is_of_crate(&ty, name) {
                self.wrong(Kind::Name, span, format!("{ty} has a `{name}` already"));
            }
        }
        self.method_heads(&Name { text: key, span: one.target.name.span }, &[], &one.methods);
    }

    /// Checks that such a type has what its traits ask for.
    pub fn has_traits_far(&mut self, one: &Implement) {
        let (Some((key, _)), Some(contract)) = (self.known_far_type(one), &one.contract) else {
            return;
        };
        let name = Name { text: key, span: one.target.name.span };
        self.has_traits(&name, std::slice::from_ref(contract), &one.methods);
    }

    /// The methods with their lines.
    pub fn added(&mut self, one: &Implement) -> Option<Added> {
        let (key, ty) = self.known_far_type(one)?;
        let contract = one.contract.as_ref().map(|contract| self.full(&contract.name.text));

        let methods: Vec<Function> = one.methods.clone();
        let methods = self.methods_of(&key, &methods);
        Some(Added { key, ty, contract, methods, span: one.target.name.span })
    }

    /// Whether the type of a crate has a method with this name.
    fn is_of_crate(&self, ty: &Type, name: &str) -> bool {
        match ty {
            Type::Rust(one) => self.has_rust_method(one, name),
            _ => false,
        }
    }

    /// The type that such lines are for. When it cannot get methods, that is said.
    fn far_type(&mut self, one: &Implement) -> Option<(String, Type)> {
        let ty = self.type_of(&one.target);
        if ty == Type::Broken {
            return None;
        }

        let key = self.key_of(&ty).filter(|key| self.type_of_key(key).is_some());
        if key.is_none() {
            let name = &one.target.name;
            let message = match ty.key() {
                Some(_) => {
                    format!("`{}` is of another file, and gets its methods there", name.text)
                }
                None => format!("{ty} gets no methods so far"),
            };

            let write = format!("def f(it: {ty}):");
            self.wrong_type(name.span, message, "write a function that takes one", write);
        }
        key.map(|key| (key, ty))
    }

    /// The same where everything about it was said before.
    fn known_far_type(&mut self, one: &Implement) -> Option<(String, Type)> {
        let found = self.found.len();
        let made = self.far_type(one);
        self.found.truncate(found);
        made
    }
}

/// Whether methods are known under a name that is of no file.
pub fn is_far(key: &str) -> bool {
    key.starts_with("::")
}

/// The name that the trait for such methods has: `IntMethods` for `::int`.
pub fn methods_name(key: &str) -> String {
    let mut letters = short(key).chars();
    let first = letters.next().map(|letter| letter.to_uppercase().to_string());
    format!("{}{}Methods", first.unwrap_or_default(), letters.as_str())
}
