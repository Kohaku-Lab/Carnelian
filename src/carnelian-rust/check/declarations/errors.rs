//! Which classes are errors, and which errors a function may raise.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::syntax::tree::Name;
use crate::types::builtins::ERRORS;
use crate::types::short;

/// The class that every error is a kind of.
const BASE: &str = "Exception";

impl Checker {
    /// Whether a class with this base is an error.
    pub fn is_error(&mut self, base: Option<&Name>) -> bool {
        let Some(base) = base else {
            return false;
        };

        if base.text != BASE {
            let message = format!("a class can only be a kind of {BASE} so far");
            self.wrong(Kind::Type, base.span, message);
        }
        true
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

    /// Whether a name is that of an error. If not, that is said.
    pub fn is_known_error(&mut self, name: &Name) -> bool {
        let full = self.full(&name.text);
        let is_own = self.errors.contains(&full) || self.is_taken_error(&name.text);
        if is_own || ERRORS.contains(&name.text.as_str()) {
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
