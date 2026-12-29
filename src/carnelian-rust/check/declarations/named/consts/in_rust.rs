//! The names of constants in Rust: capital letters, or small ones for the function that makes a collection.

use std::collections::HashMap;

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::syntax::tree::{Item, Name};
use crate::types::Type;

impl Checker {
    /// Checks that no constant of the file has the name of another one or of a function in Rust.
    pub fn consts_in_rust(&mut self, items: &[Item]) {
        let mut taken: HashMap<String, &str> = items
            .iter()
            .filter(|item| matches!(item, Item::Function(_)))
            .map(|item| (item.name().text.clone(), item.name().text.as_str()))
            .collect();

        for item in items {
            if let Item::Const(one) = item {
                self.is_free_in_rust(&one.name, one.name.text.to_uppercase(), "", &mut taken);
            }
        }
    }

    /// The same for one constant of a class or an enum. `taken` has the names that are there already.
    pub(super) fn class_const_in_rust<'a>(
        &mut self,
        owner: &str,
        name: &'a Name,
        ty: &Type,
        taken: &mut HashMap<String, &'a str>,
    ) {
        let is_value = ty.is_plain() || matches!(ty, Type::Str | Type::Bytes | Type::Broken);
        let rust = if is_value { name.text.to_uppercase() } else { name.text.to_lowercase() };
        self.is_free_in_rust(name, rust, &format!(" in `{owner}`"), taken);
    }

    /// Takes the name `rust` for a constant, or says what has it.
    fn is_free_in_rust<'a>(
        &mut self,
        name: &'a Name,
        rust: String,
        inside: &str,
        taken: &mut HashMap<String, &'a str>,
    ) {
        let text = name.text.as_str();
        if let Some(other) = taken.get(&rust).filter(|other| **other != text) {
            let message = format!("`{text}` and `{other}`{inside} would both be `{rust}` in Rust");
            self.wrong(Kind::Name, name.span, message);
        }
        taken.entry(rust).or_insert(text);
    }
}
