//! Objects that are keys of a dict.

use crate::check::checker::Checker;
use crate::syntax::tree::{self, Item};
use crate::types::Type;

/// The method that gives the number of a value.
const HASH: &str = "__hash__";

impl Checker {
    /// Whether a value can be the key of a dict. A class says by `__hash__` how it is found.
    pub fn has_key(&self, ty: &Type) -> bool {
        match ty {
            Type::Class(name, open) => {
                let is_said = self.hashed.contains(name) || self.says(name).hash;
                open.is_empty() && is_said
            }
            Type::Tuple(parts) => parts.iter().all(|part| self.has_key(part)),
            Type::Maybe(item) => self.has_key(item),
            ty => ty.is_key(),
        }
    }

    /// Checks that a class with a number for a dict also says which of two are equal.
    pub fn finds_an_equal(&mut self, item: &Item) {
        let Some(one) = says_a_number(item) else {
            return;
        };
        let name = &one.name.text;
        let ty = Type::Class(name.clone(), Vec::new());
        if !one.generics.is_empty() || self.has_equal(&ty) {
            return;
        }

        let hash = one.methods.iter().find(|method| method.name.text == HASH);
        let span = hash.map_or(one.name.span, |method| method.name.span);
        let message = format!("a dict also asks which `{name}` are equal, and nothing says that");
        let write = format!("def __eq__(self, other: {name}) -> bool:");
        self.wrong_type(span, message, "say it, too", write);
    }
}

/// The class in an item, if it says a number by which a dict finds its values.
pub fn says_a_number(item: &Item) -> Option<&tree::Class> {
    match item {
        Item::Class(one) if one.methods.iter().any(|method| method.name.text == HASH) => Some(one),
        _ => None,
    }
}
