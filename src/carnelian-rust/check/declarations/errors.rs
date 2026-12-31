//! Which classes are errors, and which errors a function may raise.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::source::Span;
use crate::syntax::tree::{Name, TypeName};
use crate::types::builtins::ERRORS;
use crate::types::rust::error_name;
use crate::types::short;

/// The class that every error is a kind of.
const BASE: &str = "Exception";

impl Checker {
    /// Whether a class with these bases is an error.
    pub fn is_error(&mut self, bases: &[TypeName]) -> bool {
        bases.iter().any(|base| base.name.text == BASE)
    }

    /// The errors a function says it may raise.
    pub fn raised(&mut self, written: &[Name]) -> Vec<String> {
        let mut raises = Vec::new();

        for name in written {
            let full = self.full(&name.text);
            if raises.contains(&full) {
                let message = format!("`{}` is there twice", name.text);
                self.wrong(Kind::Name, name.span, message);
            } else if self.is_known_error(name) {
                raises.push(full);
            }
        }

        raises
    }

    /// The single type a callback gives on failure, shared by all equal sets in this file.
    pub fn callback_failure(&mut self, errors: &[String], span: Span) -> Option<String> {
        self.named_failure(errors, span, None)
    }

    /// The same type, under the name that a function with a `yield` gives it.
    pub fn named_failure(
        &mut self,
        errors: &[String],
        span: Span,
        producer: Option<&str>,
    ) -> Option<String> {
        let mut key = errors.to_vec();
        key.sort();
        if let Some((name, _)) = self.callback_errors.get(&key) {
            return Some(name.clone());
        }

        let name = match errors {
            [] => return None,
            [error] if error == "IoError" => return Some("std::io::Error".to_owned()),
            [error] if error == "ParseError" => return Some("crn::ParseError".to_owned()),
            [error] => return Some(self.taken_type(error).unwrap_or(error).to_owned()),
            _ => {
                let mut name = match producer {
                    Some(name) => error_name(name, None),
                    None => format!("CallbackErrors{}", self.callback_errors.len() + 1),
                };

                while self.classes.contains(&name)
                    || self.enums.contains_key(&name)
                    || self.written_types.contains_key(&name)
                    || self.traits.contains_key(&name)
                    || self.callback_errors.values().any(|(used, _)| *used == name)
                {
                    name.push('_');
                }
                name
            }
        };

        self.callback_errors.insert(key, (name.clone(), span));
        Some(name)
    }

    /// Whether a name is that of an error.
    pub fn is_error_name(&self, name: &str) -> bool {
        let is_own = self.errors.contains(&self.full(name)) || self.is_taken_error(name);
        is_own || ERRORS.contains(&name)
    }

    /// The same. If it is none, that is said.
    pub fn is_known_error(&mut self, name: &Name) -> bool {
        let full = self.full(&name.text);
        if self.is_error_name(&name.text) {
            return true;
        }

        if self.classes.contains(&full) {
            let message = format!("`{}` is no error, and only an error is raised", name.text);
            let write = format!("class {}({BASE}):", name.text);
            self.wrong_type(name.span, message, "make it one", write);
        } else {
            let known: Vec<String> = self.errors.iter().map(|one| short(one).to_owned()).collect();
            let names = known.iter().map(String::as_str).chain(ERRORS);
            let message = format!("there is no error `{}`", name.text);
            self.unknown(name.span, message, &name.text, names);
        }
        false
    }
}
